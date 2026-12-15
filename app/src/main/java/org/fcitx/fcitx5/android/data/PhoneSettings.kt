/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.content.SharedPreferences
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.float
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.KotlinHost
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupLocal
import org.fcitx.fcitx5.android.engine.runtime.TableSettings
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.Profile
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

/**
 * The settings and input methods a backup of any platform carries, where Android has them: [prefs], and fcitx's files
 * under [config]. Read for an undo, they carry besides what a backup does not: what was not set, and the files as they were.
 */
internal class PhoneSettings(private val prefs: SharedPreferences, private val config: File) {

    private val engineConf get() = File(config, EngineOptions.PATH)
    private val profile get() = File(config, PROFILE)

    fun local(): BackupLocal {
        val all = prefs.all
        val settings = buildJsonObject {
            put("v", SCHEMA.version)
            putJsonObject("values") {
                for (key in SCHEMA.prefs.keys) all[key]?.let { put(key, primitive(it)) }
            }
            putJsonArray(UNSET) { SCHEMA.prefs.keys.filter { it !in all }.forEach { add(it) } }
            put(FILE, textOf(engineConf))
        }
        return BackupLocal(whole(settings.toString()), whole(methods { put(FILE, textOf(profile)) }.toString()))
    }

    /** For a backup: the engine's options by their values too, nothing only this phone puts back. */
    fun carried(): BackupLocal {
        // what is applied and not yet written, so the settings' file has the same
        prefs.edit().commit()
        val all = prefs.all
        val options = EngineOptions().apply { load(textOf(engineConf).orEmpty()) }
        val settings = buildJsonObject {
            put("v", SCHEMA.version)
            putJsonObject("values") {
                for (key in SCHEMA.prefs.keys) all[key]?.let { put(key, primitive(it)) }
                for ((key, type) in SCHEMA.engine) options[key]?.let {
                    put(key, when (type) {
                        "bool" -> JsonPrimitive(it == EngineOptions.TRUE)
                        "int" -> JsonPrimitive(it.toInt())
                        else -> JsonPrimitive(it)
                    })
                }
            }
        }
        return BackupLocal(whole(settings.toString()), whole(methods().toString()))
    }

    private fun primitive(value: Any) = when (value) {
        is Boolean -> JsonPrimitive(value)
        is Number -> JsonPrimitive(value)
        else -> JsonPrimitive(value.toString())
    }

    private fun methods(more: JsonObjectBuilder.() -> Unit = {}) = buildJsonObject {
        put("v", 1)
        putJsonArray("enabled") { enabled().forEach { add(it) } }
        putJsonArray("offered") { KotlinHost.available.forEach { add(it) } }
        more()
    }

    private fun load() = Profile.load(textOf(profile), KotlinHost.available, appContext.getString(R.string.host_default_group))

    private fun enabled() = load().currentGroup().inputMethods

    /** On disk as it returns. */
    @Throws(IOException::class)
    fun writeSettings(json: String) {
        val root = Json.parseToJsonElement(json).jsonObject
        val values = root.getValue("values").jsonObject
        val editor = prefs.edit()
        for ((key, type) in SCHEMA.prefs) (values[key] as? JsonPrimitive)?.let { put(editor, key, type, it) }
        root[UNSET]?.jsonArray?.forEach { editor.remove(it.jsonPrimitive.content) }
        if (!editor.commit()) throw IOException("settings not written")
        if (FILE in root) return putBack(engineConf, root)
        val engine = toppedAsBefore(values.filterKeys { it in SCHEMA.engine })
        if (engine.isEmpty()) return
        val options = EngineOptions().apply { load(textOf(engineConf).orEmpty()) }
        for ((key, value) in engine) {
            val text = value.jsonPrimitive.content
            options.set(key, if (SCHEMA.engine[key] == "bool") (if (text == "true") EngineOptions.TRUE else EngineOptions.FALSE) else text)
        }
        write(engineConf, options.text())
    }

    // a table's AutoSelect without its TopOnNext is from before there was one (an older backup): 顶字 as AutoSelect had it, as
    // typist's topped_as_before and EngineOptions.load
    private fun toppedAsBefore(engine: Map<String, JsonElement>): Map<String, JsonElement> = engine + engine.mapNotNull { (key, value) ->
        val group = key.removeSuffix("/${TableSettings.AUTO_SELECT}").takeIf { it != key } ?: return@mapNotNull null
        val top = "$group/${TableSettings.TOP_ON_NEXT}"
        (top to value).takeIf { top in SCHEMA.engine && top !in engine }
    }

    private fun put(editor: SharedPreferences.Editor, key: String, type: String, value: JsonPrimitive) {
        when {
            value.isString -> editor.putString(key, value.content)
            type == "bool" -> editor.putBoolean(key, value.boolean)
            type == "float" -> editor.putFloat(key, value.float)
            else -> editor.putInt(key, value.int)
        }
    }

    @Throws(IOException::class)
    fun writeInputMethods(json: String) {
        val root = Json.parseToJsonElement(json).jsonObject
        if (FILE in root) return putBack(profile, root)
        val now = load()
        val enabled = root.getValue("enabled").jsonArray.map { it.jsonPrimitive.content }
        write(profile, now.with(now.currentGroup().withInputMethods(enabled, KotlinHost.available)).text())
    }

    private fun putBack(file: File, root: JsonObject) {
        val text = root.getValue(FILE).jsonPrimitive.contentOrNull
        if (text != null) write(file, text) else if (file.exists() && !file.delete()) throw IOException("${file.name} not deleted")
    }

    private fun textOf(file: File) = if (file.isFile) file.readText() else null

    private fun write(file: File, text: String) {
        file.parentFile!!.mkdirs()
        val temp = File(file.parentFile, "${file.name}.restored")
        FileOutputStream(temp).use { it.write(text.encodeToByteArray()); it.fd.sync() }
        if (!temp.renameTo(file)) throw IOException("cannot put ${file.name} in place")
    }

    private class Schema(val version: Int, val prefs: Map<String, String>, val engine: Map<String, String>)

    companion object {
        private const val PROFILE = "profile"

        private const val UNSET = "unset"
        private const val FILE = "file"

        // each key a backup carries with its type
        private val SCHEMA by lazy {
            val root = Json.parseToJsonElement(checkNotNull(PhoneSettings::class.java.getResource("/settings/schema.json")).readText()).jsonObject
            fun JsonObject.text(name: String) = get(name)?.jsonPrimitive?.content
            val carried = root.getValue("settings").jsonArray.map { it.jsonObject }.filter { it.text("local") != "true" }
            fun of(vararg stores: String) = carried.filter { it.text("store") in stores }.associate { it.text("key")!! to it.text("type")!! }
            Schema(root.getValue("version").jsonPrimitive.int, of("app", "theme"), of("engine"))
        }

        /** A half surrogate pair (a name cut within an emoji) would not go through to Rust. */
        fun whole(text: String) = text.encodeToByteArray().decodeToString()
    }
}
