# Themes

The files, the drawing by a theme, packs and the skins of other input methods. The app's other pages: [app.md](app.md).

## Theme files (`data/theme/`)

A custom theme is `files/host-theme/<name>.json` and the files it names beside it, by file name
(a picture's source and its portrait and landscape cuts, key images, fonts). The json is format
**3.0**: `version` first, then `name`, `isDark`, `palette` (24 colours: the 21 of 2.1 and
`keyBorderColor`, `keyHintColor`, `toolbarIconColor`), `picture` (or null), `base`, `bar`, `keys`,
`text`. It is keyboard-scene's `ThemeLook` (`scene/look/`, with `LookDefaults`) one to one, read and written by the Rust scene's `look/`
(`CustomThemeSerializer` over `SceneFiles.lookRaised` and `lookSaved`): no field has a default, a field
missing or not known is an error, and so is a value out of range (`ThemeLook`'s own rules). The text is read as JSON
first (a key twice: the last; a byte order mark refused), then its fields (a number in quotes or `8e0` for an int
refused), within limits (1,000,000 characters, a string 4,096, 32 deep), which saved themes and imports all pass. The
user is told in one line that a file does not read (`exception_theme_unreadable`), its fault in the log. In a Parcel it is `LookBytes`, the values alone. `keys.overrides` maps a key's name
(`KeyNames`: `<board>/<key>`, `*/<role>` for a function key on every board) to its own fill,
pressed face and label; a name no board here has (a later build's board) is read, kept and drawn
by none. A key's style is its board's own name, then `*/` (roles only), then its kind's; each field
falls through by itself (`KeyStyleResolver`). Every key a theme can reach has `KeyDef.name`, its
keyboard the board (`BaseKeyboard.themeBoard`, the scene key's id); `ThemeKeyNamesTest` holds the
two to `KeyNames`.

Reading an older json (`CustomThemeSerializer`, newest first: 3.0 ← 2.1 ← 2.0 ← 1.0): 2.1 → 3.0
keeps the colours and the picture (one portrait cut, its rect and turn, brightness; no blur), and
gives the default keys, text and a transparent bar (`LookDefaults.look`). The key style settings
before 3.0 were global (`ThemePrefs`' border, radius and gaps as the page's levels set them; the
stroke, ripple and the two panels' radii were hidden, never set by a user, so read as the defaults
whatever an old backup has, and removed with the rest); `ThemeLookMigration`
moves them into the themes by one rule: **a theme read in an older format gets the settings as its
keys** (`LegacyLook.applyTo`, while they are in the prefs and not the defaults), saved again as 3.0 with
its mtime kept. A 3.0 theme is never changed by them, so a backup from before restored (the
settings come back with it) leaves the themes made since as they were. `ThemeLookMigration.settle`
(copy a built-in theme in use with them, once a theme however many slots have it, a failed save
too; put the copy in its place, remove the settings, tell once) runs at `ThemeManager`'s start (`settleKeyStyle`), not while the themes are not
settled or a migration's write-back failed this start (`ThemeFilesManager.rewriteFailed`): a copy
not saved leaves its slot and every setting for the next start. A Monet theme in use is not copied
(its colours follow the wallpaper): the settings are kept, encoded, as hidden `monet_key_style`
(`ThemeLookMigration.MONET_KEY`), and Monet's look (`Theme.Builtin.followsSystem`) is the defaults with them
(`ThemeLookMigration.monetLook`). The page's 按键样式 has four settings of its own, new keys (`key_border_choice`, `key_h_spacing_choice`, `key_v_spacing_choice`, `key_radius_choice`; not 0.5.0's, which the migration reads): each 跟随主题 (the default) or a value over the theme's `blocks`, the across or the up-and-down half of `gap` (`h`/`hLand`, `v`/`vLand`), `radiusDp` (ime-core's `KeyStyleChoice`; a block theme made flat gets a transparent bar's colour, as `LegacyLook.applyTo`); then a line on what following means (标点位置 moved to 按键).

0.5.2 had one spacing, `key_spacing_choice`: `ThemePrefs.migrateKeySpacing` (from `ThemeManager.prefs`, at every start, so a restored backup's too) moves it into both, each the same level by name, a stored one kept, the old key dropped (`KeySpacingMigrationTest`). The levels are stored by enum name, so one added keeps the others' meaning: 纵向's 很紧凑 (`VeryCompact`, 0.6.1, `KeyStyleChoice.V_VERY_COMPACT`, 2 dp upright and on its side, as 横向's 紧凑) is up and down only, and a version without it reads it as following and writes 跟随主题 back over it (`readOrReset`): reset there, not kept.

At the keyboard height 紧凑 the room above and below a key is `Gap.vCompact`/`vLandCompact` (40 % of it), which the engine's `look/theme.rs` writes as `@compact key` and `@compact @landscape key` insets, so it holds for the theme's gap and a chosen level alike, and the keys get the room (the board's height is the level's); the built-in theme files carry the two lines (`scene/tests/look_theme.rs`).

A 4.0 pack gets the key style settings key by key in the scene (`Env.keyStyle`, below), the vertical level shrunk at 紧凑 by `Gap.compact` there too; at 跟随主题 it is drawn as its file says and its author writes `@compact key`.

HarmonyOS has no Monet theme, and `system()` in a theme takes its fallback (gap P90). Looked into 2026-12-25: an app may call
only `wallpaper.getColors` (no permission, deprecated since API 9); its successor `getColorsSync` is the system apps' alone. In
OpenHarmony's source the old call has no such check and gives one colour, the wallpaper's main one. The emulator (6.1.0.126, API
24) cannot tell what a phone does: `canIUse` says the wallpaper is there, but the module is undefined and a call throws, so any
use has to be guarded or the keyboard crashes. To be tried on a phone: whether the module is there, whether `getColors` answers a
third-party keyboard, whether the colour is the wallpaper's or a constant, and whether `on('colorChange')` tells of a new one. No
answer there, and the gap becomes 做不到.

### Drawing a theme

A style property added to format 4 goes into the Rust scene, which reads, writes and draws themes on every platform: `PROPERTIES` and the
value's check in `theme/values.rs`, the writer, `cascade.rs` where it is asked for, and which parts read it in the reader (elsewhere it
is warned of); then `docs/theme-format.md`, which `theme_format_doc.rs` holds to the code, and the theme maker's panel and skill.

All the keyboard draws reads `ThemeManager.shownLook(theme)`: the theme's look under the 按键样式 settings (the theme's own when all follow it; one cached look, the same object while the theme's look and the settings stay, as `ThemeAssets` keys on it). Every reader under `input/` and the theme page's preview use it, even those that read colours only, so a guard test (`KeyStyleThemeTest`) can forbid `.look` there. A theme's thumbnail, export, save and the migration read `Theme.look`, the theme's own.

Every key is drawn by `ScenePainter` (`input/keyboard/canvas/`) from the scene's ops: shadow, fill, border, the pressed
face apart. A fill is a colour, a nine-slice image (`NineSliceLayout`, drawn at the sample it was decoded at) or the
picture showing through (`ThemePictureDrawable`/`PictureHost`: the picture as `PictureWindow.centerCrop` lays it under the
whole keyboard, found at the view's place in the window, so a key, the bar and the base line up). ime-core's
`KeyFaceGeometry` is left to the theme list's thumbnails (`ThemeThumbnailKeys`). The bar is none (blocks: the base shows),
its colour, or the picture's part; panels (expanded candidates, clipboard, status area) use the bar's
colour only over flat keys (`ThemeColors.panel`). Key text is `keyScale` of its size in the theme's
font (`ThemeAssets.typeface`, the weight asked); hints, marks and the bar's icons take
`keyHintColor` and `toolbarIconColor`.

The app's own panels take what the theme in use sets of them (060-render-p3 T7b; §16: their native
views know the colours and a few properties), read through `ScenePanels` (input/keyboard/canvas) from the
engine's `PanelLooks`, whose defaults are the look the app worked out itself before, so a theme 3.0's
looks as it did; the scenes are the window's (`SceneWindow.scenes`: not `@floating` nor a placement's), a fill a
colour alone (a picture's warned of and ignored), and a look that made no theme has that
look of before worked out of its colours. `clipboard` (fill, radius, color): an entry's card and a split
entry's pieces (`ClipboardEntryUi`, `ClipboardChunksUi`), not set the `clipboardEntry` colour, the keys'
text, half the keys' radius (as 按键圆角 sets it, whatever `@flat`: the P2 rule, once
`ThemeColors.entryRadius`). `picker` (fill, under the grid) and its part `categories` (fill, color; the one
shown `picker:selected categories`): the symbols' column (`PickerSideUi`: the bar's colour, the one shown
the keyboard's, the text the keys' at 60% and, shown, opaque) and the emoji's tabs (`PickerTabsUi`: on the bar, at 50%).
`editing` (fill, radius): its buttons (`TextEditingButton`), not set the keys' colours, blocks or the flat
grid of lines as the keys (a radius then nothing), the corners twice the keys' dp as as many px (its old
setting's look), pills where the keys are; a fill set is a block whatever the keys. `voice` (fill, blur 0–25 dp) and its part `mic` (fill, icon-color): the mask's
colour (not set, the keyboard's at `PanelLooks.MASK_ALPHA`), its frosted glass (`VoiceGlass.Blur.of`: three
box blurs of the radius, as the picture's, on the keys taken 2 to 8 times smaller, under 4 px a little more; 0, none, the keys plain
under the colour; not set, the glass of before), the microphone's bubble and bars (the accent colour at
`MIC_ALPHA`, and whole). The glass is one picture of the keys taken once on every API: RenderEffect is API 31's
and blurs a view's own drawing, not what is under it. The bars (`VoiceWaveView`) step on the vsync about 30 times a second and are drawn only when one moves half a pixel (quiet, they are dots that do not change): where the GPU has no partial updates each frame redraws the keyboard's whole window, at 60 a second more RenderThread CPU than the recognizer's. The ink written over the letters is the
style of 0.6.0's handwriting pad (`handwriting/pad`'s `ink-color`, `ink-width` 1–8 dp; `ScenePanels`, the board itself
gone, its other rules and layout warned of as doing nothing): its colour where it stands out from the letter keys
3:1 (`HandwritingMode.inkColor`), else the keys' text; 3.5 dp unset. `grid` / `grid-color` are warned of as doing nothing.

`ThemeAssets` (`data/theme/`) decodes off the main thread and caches for one theme's files at a time:
the picture once an orientation at the width it is drawn (halved while wider, and till it is at most
2048² pixels and 4096 high, so a 4096 cut is not held whole), its blurs from that (`BoxBlur`), each
once a width it is drawn at within a tenth (the last three widths a blur is drawn at kept, never one still being made or waited for; a floating keyboard's blurred as much as the docked one),
decoded ahead when the theme is picked and when the screen turns at every blur it shows (`prefetch`,
`ThemeLook.pictureBlurs`; where nothing draws the picture sharp it is let go once no blur is still being made of it, up to
16 MB, and decoded again, as fine, for another width's blur; decoding and blurring outside the cache's lock, one decode a picture however
many ask; a prefetch run after another theme was picked decodes nothing and keeps nothing). A view
drawing does not wait for a picture another thread decodes (`pictureOrLater`): it draws the same picture as
much blurred for another width where one is kept (`standIn`; a key drawn so is not kept recorded), else the colour, and
is drawn again once it is in; a board's key
images when the board is made (`boardImages`, the names it can reach: `KeyStyleResolver.imagesOn`; a
keyboard of no board name, the number row or a search's keys, its kinds' and roles'), at the sample
`KeyImageBudget` gives, the boards least recently made dropped past 24 MB; fonts once. A file that
does not decode, or runs out of memory, is none (its colour drawn). A theme of other files (another
picture, a crop, a key image) drops it all, a theme of none too (a plain theme picked lets a picture
go); a colour, brightness or blur changed keeps what was decoded. A save, a delete and an import clear
it (`ThemeManager.filesChanged`: a file of the same name may have new bytes) and count a `generation`;
the theme in use written anew is told as changed even if it reads the same (imported again with another
picture), so the keyboard and the settings' preview are made anew with the new files. `PictureHost`
asks it once a blur, base size and generation, then lays the picture by the views' places added up from their parents (the
window asked only under a scaled view).
The theme list's thumbnails (`ThemeAssets.thumbnail`) are its portrait cut decoded 160 dp wide on the
same thread, blurred as on the keyboard, 12 MB of them kept; one that does not read is not kept.

The app does not edit themes (user, 2026-11-03). 新增主题 is a menu (`ThemeAddMenu`, 060-render-p3 M5,
replacing 0.5.x's import picker opened directly): 导入主题文件, the import picker; 在网页上制作 (a second
line 做好后回到这里导入), the web theme maker (`web/theme-maker`, `Const.themeMakerUrl`,
https://sraw.github.io/youmo-ime/theme-maker/ as `pages.yml` publishes it) opened in a browser by
`openUrl`: the app has no network permission, so no WebView. The user docs link the page too. A theme file is `<name>.theme`, a zip inside (user, 2026-11-04, so it is not taken for any zip): exported under that name as `application/octet-stream` (a provider may add `.zip` for `application/zip`), and the import picker shows every file (`*/*`, `.theme` has no MIME type) and takes only a display name ending `.theme` (ime-core's `ThemeFileName`; `.zip`, an earlier 0.5.1's or the page's, or no name, is refused with `exception_theme_filename`, which says to rename it). An export is always a theme 4.0 pack (below). The theme list
applies, imports, and on a long press exports or deletes one of the user's (Monet exports
`Theme.Builtin.toCustom()`: its colours now and the key style it keeps, fixed, named as 0.5 named it,
`MonetLight#<primary>`). A built-in theme of two versions is one card (`ThemeCards`, the theme page's
list and the light and dark slots' dialogs alike): a small 浅/深 on its thumbnail shows the other version
and picks nothing (its touch target 48 dp, the chip in its corner; read out as the version shown and what a
tap does, `theme_version_*_switch`), a tap on the card picks the one shown; the version a slot or the theme
in use is shows, and its mark only while it is shown (dark over light over in use; a slot's dialog opens on
the slot's version and keeps the theme picked, not the card: `SimpleThemeListAdapter.selectedTheme`). A custom theme an older build's edit page
made is listed, used, exported and deleted like any other. Thumbnails (`ThemeThumbnailUi`) draw four rows of the
theme's keys in little (`ThemeThumbnailKeys`, colours only: no key image decoded) over its base
(its colour, or its picture: `ThemeAssets.thumbnail`).
In each built-in theme the first candidate and a popup's or menu's chosen cell stand 3:1 from what is under them, a candidate's number 4.5:1
(`chosen.rs`'s `what_is_chosen_reads_in_every_built_in_theme`, which lets Pixel's and AMOLED 黑's popup off at 2.75: Android's own blue and teal, left by the user, as the Enter key's pair in the colour themes' menus). A bar button that is on has only its icon's colour, as the
user chose; `tests/bar_on.tsv` holds that colour, so one a theme moves for the cells above needs another name for the bar.

**Built-in themes** (060-render-p3 T3) are theme 4.0 files, `lib/keyboard-scene/src/commonMain/themes/`
(material, pixel, monet with `variants="light dark"`; amoled-black dark only; nord, deep-blue, monokai
are kept there for the web's starting points and the tests' packs, not listed by the app since 0.6.0),
which the web reads as well; the build copies them as raw resources `scene_theme_<name>` (`-` → `_`)
beside the layouts. **Built-in packs** (060-builtin-themes) are theme 4.0 packs with pictures, sounds and
effects (简蓝 … 多巴胺), raw resources `builtin_theme_<id>.theme`: `BuiltinPacks` unpacks them once a
version into the device-protected storage's `noBackupFilesDir/builtin-themes/v4/<name>/`
(`createDeviceProtectedStorageContext()`: so the packs are there before the first unlock too) and lists them as `Theme.Pack(builtin = true)`
through the same `ThemePackFiles.list` as the user's (`ThemeManager.BuiltinPackThemes`, listed last); never
deleted, exported as a pack is; one of the user's of the same name (imported before) is listed instead, an
import of such a name refused. The names the settings had for the dropped ones (`BuiltinThemeFiles.RETIRED`,
and `LEGACY`'s 0.5 names of them) move to the closest built-in pack (`ThemePrefs.migrateThemeRefs`) and stay
reserved (`ThemeManager.clashesBuiltin`). Picked in the list while following the system (`ThemeSlots`), a theme
of two versions sets each slot its version, one of one version both slots. An imported theme's version is
the slot's as a built-in's is, but where the slot's `_kept` is false (`youmo_themes::shown`, Android's own
`ThemeManager.evaluateActiveTheme`; `themes/tests/shown.tsv` holds both): 0.8.0 showed an imported pair in the
system's version whatever the slot named, so a slot it wrote goes on so. Every choice of a theme writes the slot
and `<slot>_kept` together, true where it names a version (`ManagedThemePreference.setValue`; HarmonyOS's
`themePuts`; iPhone's `ThemeModel.set`): a new way to choose a theme must too, and what puts a slot back to its
default takes the mark with it. A restore sets it false for a slot of a backup without it, and for one that names no version (`settle_themes`).
An import never changes it, nor the version the slot names, while the theme keeps its name: `x#dark` chosen, x replaced by a
pack of one version is shown in that one (Android's `getTheme`), and by one of two again in the dark. x chosen while
it had one version follows the system once it has two. On the iPhone, not following the system, the card of the theme
in use shows, and a tap on it keeps, the version in use (`ThemeModel.startDark`, HarmonyOS's `ThemeCard.startDark`);
版本 has neither chosen where the mark is false. `BuiltinThemeFiles` reads them (`ThemeManager.BuiltinThemes`, Monet's first): each
version a `Theme.Builtin` of that version's 24 colours (`reader.rs`'s `REQUIRED_COLORS`; the native code reads
those as before) drawn as `LookDefaults` with them, which is what the files' styles say
(`scene/tests/look_theme.rs`: every built-in theme draws as its colours with the default look). Monet's colours are `system(role, fallback)`: `ThemeMonet.systemColors` gives the roles from
Android 14 (the light bar `surface-container-highest`, the dark `surface-container-high`), on 12 and 13
the palette tones 0.5 approximated them with (every role, the two 0.5 had none for, the light high and
the dark highest, the tones nearest Material's between their neighbours), before 12 none (the fallbacks: 0.5's static MD3 colours);
re-read on a configuration change (`onSystemPlatteChange`) and when the key style is settled. Transparent's
two are no built-in theme: test data, `commonTest/data/transparent.xml`.

The settings name a built-in theme by **reference**: its file's name and version, `pixel#dark`, or its
name alone where it has one (`deep-blue`; `deep-blue#dark` finds it too). `ThemeManager.getTheme` finds
the user's theme of that name first, then the built-in, then the built-in of that 0.5 name (a slot not
moved yet). `ThemeManager.listCustomThemes` lists the user's themes and sets the slots right with them,
at the start and at every `refreshThemes` (themes not settled at the start may be since, A4; a refresh
that changed a slot syncs the device-encrypted copy). A json whose file name is not its theme's name (put
there by hand) is renamed to `<name>.json` as it is listed (not listed where that is another's json), as
save, delete and the moves write that file. A theme of the user's named as a reference is now
(`monokai`, `pixel#dark`: 0.5's import refused only 0.5's names) would hide the built-in one, so before
the slots are moved `ThemeFilesManager.moveClashing` saves it again under a UUID of its name (its files
as they are, its json's age kept), `ThemePrefs.renameThemeRefs` points every slot naming it at the copy
(committed), and only then its old json goes: a kill anywhere leaves each slot on a json there is, the
next start finishes onto the same UUID (where that name holds another theme already, the first of
`<name>#1`, `<name>#2`… free or holding this copy). Not while the themes are not settled or before the
first unlock (none listed). Then `ThemePrefs.migrateThemeRefs` moves a slot (`normal_mode_theme`,
`light_mode_theme`, `dark_mode_theme`) naming one by its 0.5 name (`PixelDark`, `MonetLight`,
`BuiltinThemeFiles.LEGACY`) to its reference, unless a theme of the user's has that name or may have it
(`ThemeFilesManager.mayHoldThemes`, the directory read once: its json there unread, or the directory not
read; such a slot is read as the built-in theme meanwhile); a name of no theme stays (the default). No
mark: no old name is written any more and an import of one (or of a reference) is refused
(`exception_theme_name_clash`; a skin of another input method's, whose name the user cannot reach, gets 「（皮肤）」 after its
name: `told_apart`), so it runs at every start and a backup of an older version, or the
device-encrypted copy an older version wrote, is moved as it is read; `syncToDeviceEncryptedStorage`
copies the references as they are now. Before the first unlock nothing is moved, so a user's theme name
there that is a reference now (`monokai`, in a copy synced before the theme was moved) reads as the
built-in theme until the unlock.

Import (`ThemeFilesManager.openTheme`, its 3.0 branch `importJson`) takes the json and every file it names, by file name only
(never a path, never a `.json`, never `.saving`); it checks all before copying any, so a refusal leaves nothing.
Only the zip's top-level files are taken (`extract(keep = ThemePackFiles::unpacked)`: also `layouts/`, which a 3.0 theme does not read, and no dot-file): an entry in a folder (a Mac's `__MACOSX/`)
is counted and its bytes metered, never written. Limits (`ThemeAssetLimits`, the numbers in the messages
read from it), counted as the zip is unpacked (a zip bomb stops at the first entry past one; a directory
is an entry): 300 entries, 32 MB a file, 64 MB in all; a picture's cuts 4096 px a side (the source photo
is not limited); a key image 1024 px a side and 2 MB; a font a file's 32 MB and it must load; 400
overrides. The json is the zip's top `.json` that is not a Mac's `._` attributes file. A file another
theme names is a clash (`exception_theme_file_clash`): a listed theme's files, and of a json not listed
(a later build's, one that does not decode) every string in it that is the name of a file in the dir,
read loosely; one no json names (an orphan: an older backup's json put back over a 3.0 theme's) is taken
over. A json of the theme's name that is not listed is replaced, its files with it if it decodes (a file
of it missing), except a later build's: kept, the import refused (`exception_theme_newer_kept`). A
later build's format imported is refused in the user's words (`CustomThemeSerializer.UnknownVersion`).

Where the engine library did not load (`SceneFiles.loaded`) nothing is known of a theme's file, so none is listed, checked,
written, renamed or deleted, nor called broken, and what a start does to them (the packs' 分词 and layouts, a replacement not
finished, the old key style settings, a pack that never drew) waits for one that can, its markers and records as they were; the
settings keep the names of themes not listed (`ManagedThemePreference`). The four built-in ones are there, by the same
references, each in Pixel's colours (`BuiltinThemeFiles.unread`); an import, an export or a save says `engine_unavailable_here`
(`EngineNotLoaded`). `StartWithoutLibraryTest` holds the user's folder, the settings and the marks to this, and the next start to
what one with the library all along leaves.

Every write is whole or not at all: a theme's json and an import's files are written in `.saving/` in
the theme dir (a directory: no import's file can be one there, no listing reads one), synced, then
renamed into place (a migration's json given its old time first), the dir synced after (where the
system lets a directory be: Linux does); what a kill left there, or a plain file of that name, is
cleared at the process's first listing. An import writes its files and its json there, then renames
the files into place and the json last, and only then deletes the files the theme it replaces had and
it does not name (never one another theme names, a json or `.saving`); if any step fails, the files it added are deleted (one of the old theme's renamed
over by then keeps the new bytes: only a rename in one directory can fail there). A migration saved
again while listing that fails (a full disk) is logged and drawn migrated all the same, saved at the
next start; `ThemeManager.saveTheme` tells the user (`theme_not_saved`, no path) and returns false. Export (a 3.0 theme's, now as 4.0: below)
takes only files of the theme dir (a planted json's other paths are refused before anything is written); 3.0's own zip
(`exportJson`, each named file once, then the json) is a test helper now (app test sources), for the web theme maker's fixtures only; delete removes
the json and every named file that is in the theme dir. Listing skips a theme with a file missing, and
one that does not read (told once, `user_data_unreadable`), leaving its file as it is.

### Theme 4.0 packs (060-render-p3 T8a)

What a theme author may write (elements, selectors, properties, limits) is [docs/theme-format.md](../docs/theme-format.md); keep it true with any change to the reader or the import's limits.

A pack is `files/host-theme/v4/<name>/`: its `theme.xml` (theme format 4, `SceneFiles.themeRead`), the
files it names (picture and cuts, `image()` fills, fonts, icons, the `<meta preview>`) and `layouts/*.xml`
(`ThemePackFiles`). Each version of it (`variants`) is a `Theme.Pack` named as a built-in's are, `<name>#light`;
one of no variants is `<name>`. Its keys, bar and popups are the engine's drawing of its own file (`Pack.drawn`:
the file as read, its files' names made paths in its folder; `SceneThemes.of`, kept by the pack and the system
colours, as `system()` colours are re-read on `onSystemPlatteChange`), not a look written again. The key style
settings reach it in the scene, not the theme: `SceneBoard` puts `KeyStyleChoice.overPack` on a pack's `Env.keyStyle`
(null at 跟随主题, and for 有边框 alone), and `SceneBuilder` lays it (`KeyStyleOver.on`) on each real key's values
after the cascade, so every selector shape, order and state (pressed too) is the pack's own; the theme maker passes
none. 纵向 keeps the pack's bottom-minus-top; 无边框 makes every key alike (the space and Return too, an image
face too): no fill, border, shadows, depth or sink; no exceptions, the owner's call (2026-11-11), what is set is
what is drawn (3.0 themes' flat look, `LookTheme`, is unchanged). A text or icon was coloured for its face, so without one it is
held against the keyboard's ground (`bar_look::on_bare`, asked by `Paint::ink`): under 2:1, as an imported skin's
words are, it takes `keyText`, else black or white, as faded as it was or no stronger than 2:1 takes (an icon of the theme's own
file not drawn as a mask keeps its alpha: its own colours would show the change); any other keeps its colour. A
gradient's ground is its every stop: what reads on one is left, a new colour reads on all. A pressed key's ground has its
`overlay` on it (`on_pressed`): as at rest where that still reads (1.5:1 for a colour not changed at rest), else judged anew.
Not over a picture or an `image()`, whose colours are not known there, nor for a word (not an icon) outlined in a colour
that reads. The iPhone draws the background colour for a picture and says so (`pictures: false` in the env), so its ground is known
(tests: `every_built_in_theme_reads_without_its_key_faces`, `sounds_key_style.rs`' `without_borders_*`); the views drawn
from a look (the theme page's preview, the thumbnail, the picture under the keys, key text font) read
`Pack.look`: `LookDefaults` with its 24 colours, its picture, and the fonts its plain `key` and `candidate`
styles name. Its icons are drawn in place of the app's of their names (`PackIcons`, above).
The list is packs, then 3.0 themes, then built-ins; a pack's versions are one card (`ThemeCards`);
`getTheme` finds a 3.0 theme of the name first, then a pack's version, then a built-in, then the built-in of
that 0.5 name (a pack is never named as either: refused at import, skipped at listing). A `Theme.Pack` keeps
no text of its file (its `stamp` is the file's time, so one imported again is another theme): `scene` reads
`theme.xml` when first drawn, and one that no longer reads is drawn as the built-in Pixel theme
(`ThemePackFiles.scene`, `user_data_unreadable` told once). The bar and panels are drawn from the pack's own
file too (`SceneBar`, `ScenePanels`: `SceneThemes.of(theme, look)`). `PackDrawGuard` writes
`noBackupFilesDir/theme-pack-drawing` (the pack's name; written, not synced: a crash keeps it) as a
`KeyboardCanvasView` is about to draw a pack's first frame of a process (`onDraw`, keyed by name and file
time: one imported again is guarded again) and deletes it once that frame is drawn: at once on a software
canvas, on a hardware one when a frame is committed (`registerFrameCommitCallback`, its glyphs and pictures
drawn on the RenderThread; `ViewRootImpl.performDraw` takes the callbacks before it draws, so one registered in
`onDraw` goes with the next frame, which `postInvalidateOnAnimation` asks for while the mark is pending, at most
`PackDrawGuard.MAX_ASKED` (3) times a pack a process: a device that calls back no commit draws no more, the mark
kept till a later frame's), only for the pack marked. A pending mark is also cleared as a keyboard canvas of the
input method (one not in an activity, whichever instance: a theme change builds the views anew) draws anything
other than that pack (`PackDrawGuard.shows`): that pack is no longer shown; a canvas in an activity (a settings
preview, a theme card) clears nothing. A window hidden before the frame after the first, the keyboard then not
drawn again, leaves the mark pending till the next show's first commit; a process ended in that gap resets the
pack falsely. A pack built and
not drawn (the keyboard made again while hidden, a settings page's sizes) marks nothing, so a process ended
otherwise resets nothing. Found at the first listing of the packs of a process (`ThemeManager.init`, or the
first `refreshThemes` once the files are settled: kept till then), the slots
naming that pack's versions are reset to their defaults (`ThemePrefs.dropThemeRefs`) and
`theme_pack_draw_failed` toasted; the pack is kept. `onSystemPlatteChange` reads the packs again (and draws
a pack in use anew) only when `ThemeMonet.systemColors` differ from the ones they took.

Import (`ThemeFilesManager.openTheme`): a zip with a top-level `theme.xml` is a pack, else it is 3.0
(`importJson`, as above; the tests of 3.0 imports call it through `openTheme`, as the theme page does). A pack is unpacked under `cacheDir/theme-import/<uuid>` (swept at the process's
first open): its top-level files and `layouts/` only (`ZipStream.extract(keep = ...)`), the rest counted and
metered as above; a folder but `layouts/` or `__MACOSX/`, or one in `layouts/`, is refused, and a zip whose
`theme.xml` is only in a folder says it must be at the top (`exception_theme_xml_top`). It is checked whole before the user is
asked (`ThemePackFiles.check`; `ThemeAssetLimits`): `theme.xml` read at this app's version (refused: does not
read, the first five problems with their lines; `min-app` newer, said as such (`ThemePackFiles.minAppVersion`: a pre-release `0.6.0-beta1` compared as 0.6.0, a development build's `-<n>-g<hash>` or `-untagged` not checked); Shift, Backspace,
Space or Enter left blank, its words and icon hidden and its face no image, as the engine resolves the key
(`SceneFiles.themeBlank`, scene `blank`) on the app's boards and the pack's own, by role, in every union of at most three
key styles' scene sets and state sets (exact: the three deciding styles win there too; sets the app is never in at
once skipped; past 512 scene sets refused, `exception_theme_too_many_scenes`), said as `board/key`;
the theme maker's `blankKeys` too; a pack that passes keeps a `.checked` stamp,
a hash of theme.xml, its layouts, the rule's number (`SceneFiles.blankRule`) and the build, so a listing checks only a pack without one), at most 1 MB, `LookTheme.MAX_STYLES` (4100: a 3.0
theme of 400 single keys written as 4.0) styles, 4 fonts, 200 icons (the reader's); its name plain, not
`.`-led, not ending `#light`/`#dark`, no built-in's file or reference, no 0.5 name
(`ThemePackFiles.builtinClash`). A 3.0 theme of the user's named by one of its references is replaced by it
(`Opened.Pack.customs`; their names recorded in `noBackupFilesDir/theme-pack-replaces` before the pack is placed,
the record put back as it was where the place fails; finished on the main thread once the pack is listed, `ThemeManager.finishReplacements`
at `packPlaced`, or at the next start's listing after a kill, for the recorded names only: a 3.0 theme beside a
pack of its name no import recorded, as a backup restored over the pack leaves, is kept and found by its name;
a recorded name no pack lists has its record dropped at a start's listing, not later, as an import may be
placing it then; the slots written with the change fired once, as the list has the pack, and the copy for before
the first unlock synced only where a slot named the theme: the slots keep the name, which then finds the
pack; a theme named `mine` replaced by a pack `mine` of two versions, the slots naming it name its version of
the same lightness, `mine#dark`, and the copy for before the first unlock is synced; then its json and the files
no other theme names are deleted, not where the slots were not written: tried again at the next listing, the
3.0 theme found by its name till then), while a 3.0 import named as a built-in theme, a 0.5 name the settings move to one, or a pack's reference is saved as `<name>-N` (`importJson`; `Imported.renamedFrom`, told by a toast, 060-pending-decisions). A folder of its name there but not listed is refused only where its
`theme.xml` is a later build's (`SceneFiles.themeLater`: a format past 4.x, or a newer `min-app`;
`exception_theme_newer_kept`; a `theme.xml` past 1 MB is not read for it, so not); any other (one that no longer reads, misses a file, hides required text, past
the packs listed) is replaced, as it could not be deleted otherwise. A new pack past `ThemeAssetLimits.MAX_PACKS` (100) too
(`exception_theme_packs`). Every file it names inside its folder (never `theme.xml`) and present; pictures
(the source photo too) and key images as a 3.0 theme's, a preview `.png`/`.webp` of 512 KB and 2048 px a side, fonts that load, icons of 64 KB in
`SvgSubset` (paths and plain fills only, numbers within ±1e6 and viewBox sides from 1e-3; no script, link, style or entity: `Xml.parse` takes no DTD); at most
16 layouts, `.xml`, 128 KB each. Warnings (not refusals): what the reader skips (a later version's names), and
key text under 3:1 on its keys in a version (`ThemePackCheck`'s contrast). The confirmation
(`ThemePackDialogs`) shows the preview, author, version, license, the format, that it replaces a pack or a
3.0 theme of the name, the layouts of the user's its boards would make (`Report.listed`, `ThemeLayoutsToList.convert`;
with 「一起导入」, ticked) and, for a pack not a skin's, what each lacks (`Report.lacking`, `theme_pack_layouts_lacks`, a
line a board and one a warning; a skin's said once, in its notes), the keyboards it replaces as they would be drawn (`ThemePackLayouts.report`: read by the
engine's reader and judged as above) with the count of their `commit:` actions (as taken, KeyData's: a pack's own
swipes are not; from the parsed layouts and the pack's fragments they include, each once: keys', variants', defaults', popup items' `send`, menu items' `do`; a
character reference counts as what it reads as), the files never used (not an app id, unreadable, refused, a fragment
no keyboard used includes), how many held or swiped settings they write are not taken (`Report.ignored`,
`theme_pack_layouts_ignored`, one line), and the warnings; 导入 places it, 取消 (or back) deletes what was unpacked.

Skins of other input methods (`ThemeFilesManager.openSkin`, picked by `ThemeFileName.isSkinFile`: `ThemeFileName.SKIN_EXTENSIONS`,
`.bds`, `.bdi`, `.bda`, `.ssf`, `.it`, `.flex`, `.yaml`/`.yml`, `.zip`, `.qisx`, and `.cskin`, `.hskin`, `.sxi`, `.apk`, `.pack` only to be
told they are not supported, an APK by its name before it is read) are converted by the crates every platform has:
`youmo-themes`' `skins::write` through `ffi`'s `skin_door` (engine-binding's `RustSkins`, the app's `SkinImport`).
`youmo-skin-zip` unpacks the file in memory (a lone YAML as itself, 1 MB at most; a ZIP holding one skin file and no
skin of its own as that one, of several `.flex` the first with a theme, a broken one passed over; a `.zip` that is no skin
refused with `exception_theme_filename`, as a theme exported under the old name most likely is; central directory, else a
local-header scan; the scene crate's `skin::limits`: 64 MB file, 5000 entries, 32 MB an entry and 128 MB in all as they
inflate, a zipped `.flex`'s counted with the ZIP's own, ratio 200 past 1 MB, no encrypted entries, a name with `..`, a
leading `/` or a drive refused); the scene crate's `skin::converter` makes a theme of it (`SkinFiles` keeps decoded images
for reuse up to 12 M pixels in all, then lets them go, while the pictures a look itself holds may be twice that,
`MAX_HELD_PIXELS`, past which the skin is refused; a keyboard picture shrunk before the bar is put on it, so a board is
never past 4096 a side); `skins::write` writes `theme.xml`, the files, the pictures as PNG and the layouts under the
converter's own names into the import's `theme-import/<uuid>`, where the same `pack()` as a pack's checks and offers them.

The job asks, the app answers. The conversion has a thread of its own (16 MB of stack: a deep file is no overflow) and
calls nothing of Java's: `RustSkins.convert` polls `next` and answers what it wants by `AndroidSkinCodec`: a picture
decoded (one past 12 M pixels is not), a font tried, a Sogou container decrypted, whether a name is a built-in theme's.
What it wants looked at is a file in the import's folder, and pixels go back a strip at a time, so neither heap holds a
skin twice. Memory a file asks for is reserved so that a refusal, not an abort, comes of too much of it
(`UnpackedTooBig`); a panic on the thread is told as a broken file; an `OutOfMemoryError` or `StackOverflowError` in the app's part
is a refusal too (`SkinImport.backstop`). A file that is not written ends it as `theme_not_saved` (`SkinNotSaved`), not as
a picture or container that does not read; a panic's trace goes to the log (`CoreLog`), without what its message quotes. A phone low on memory takes half as much of a sealed skin (64 MB).

It ends at 60 s (`SkinImport.maxMillis`: `next` refuses then, whatever the thread is at) and when the import is let go
(`ThemeFilesManager.opening` runs it interruptible on the IO threads; a pack it made is discarded). The job closed, the
thread stops at its next picture, text or file and clears the folder, if the app has not.

`Opened.Pack.notes` (`RsSkinNote`) are listed in the confirmation as not carried over. `RsSkinRefusal` maps to
`exception_skin_*` (`Unsupported` with the format's `skin_format_*`), its numbers the crate's limits. The theme keeps the
skin's name and author (no suffix: a name clash replaces, as a pack's does), but not a built-in theme's name. A skin's
boards come as layouts the confirmation offers with 「一起导入」 unticked (`ThemeListFragment`: `isChecked =
!pack.fromSkin`; `commit(withLayouts)` leaves `layouts/` out and the theme's own `min-app`). HarmonyOS's and the
iPhone's apps convert by `youmo-themes` too, the theme maker's web page and the skins' page beside it (`src/convert/`;
specs/testing.md, The skins' page) by `ffi-web` (docs/theme-maker.md).

Sogou's sealed skins are opened with a published key. It is behind the features `sealed-skins`, which the app's Gradle
builds and `ffi-web` alone turn on; the iPhone's and HarmonyOS's libraries must hold neither key nor decryption (export
compliance). `tools/check-sealed.sh` looks for the key, whole or in pieces, in what was built (a file that is no library or package
does not pass): CI finds it in Android's library and the
page's wasm and must not in the other two's, and the two release scripts refuse a package it is in.

A new format is a reader in the converter's `READERS` (the first that accepts the files
reads them, so `accepts` is narrow), and its extension in every list: `ThemeFileName.SKIN_EXTENSIONS`; `SKINS` in
`lib/engine-rs/skin-zip/src/names.rs` and `INNER` in its `lib.rs`; `SKIN_EXTENSIONS` in `web/theme-maker/src/maker.js`. The words that
name the formats: `exception_theme_filename`, `exception_skin_unknown`, `themes/src/said.rs`, the web's pages. No system
is told of a skin's extension, as each is of `.theme` (`AndroidManifest.xml`, `module.json5`, `ios/project.yml`): a skin is
picked in the app.

Some Baidu skins went through tools against unpacking: their files are plain, the ZIP's fields are spoiled, and Baidu's
own reader takes them. So does `youmo-skin-zip`. Its rules: the directory is walked by its signatures, not by the end record's counts and
length; where a count is wrong and the directory leaves a file out, the local headers are scanned, the directory kept if
that fails (where both counts are right, the file was deleted); a streamed local header's 0 is no size; a size or offset of 0xFFFFFFFF comes from the ZIP64 field, a size else from the local header,
and without an offset the local headers are scanned; there the descriptor bit is not trusted, what follows the data
decides; an entry marked encrypted is plain only if it reads to its last byte with the size and CRC-32 a header gives,
else it is refused as encrypted (no encryption is broken, no password asked). The limits hold on every one of these ways,
and entries sharing their data are read up to 64 MB in all. Tests: the ZIPs `odd` makes in its `tests.rs`, one per trick
and combined; the app's (`SkinUatSamples.spoiled`, ST-736) and the page's (`SPOILS` in `make-skin-fixtures.mjs`), one per trick.

Placing (`ThemePackFiles.place`) copies it into `v4/.saving/new-<uuid>/`, each file synced, renames an old
pack of the name aside into `v4/.saving/old-<uuid>/<name>`, renames the new one into place, syncs `v4/`, and
only then deletes the old; a failure deletes what it wrote and puts the old back. A kill between the renames
leaves the old aside: the first listing of a process puts each `old-*/<name>` back where no `v4/<name>` took
its place, then clears `v4/.saving`. A listing reads the newest `MAX_PACKS` folders and skips (logged, told
once) a pack an import would refuse: one that does not read, whose name is not its folder's, a bad or a
built-in's name, hiding the required keys' labels, or missing a file, leaving it as it is. One that passed is not read
again in the process while `theme.xml`, `.checked` and `layouts/` keep their times and sizes and the system's colours stay
(`ThemePackFiles.Passed`; that its other files are there is looked at each time); the parses of the newest 16 are kept. Delete (either
version) removes the folder. Export writes `theme.xml`, its files by name, then `layouts/`; a 3.0 theme
exports as the theme 4.0 of its look (`SceneFiles.lookXml` in `ThemePackFiles.of`, its files by the names it gives them, its candidates' font and weight as T6a's `candidate` style), Monet's as its
colours now. Backups take `v4/` with the themes; a restore replaces each pack the backup has whole (the phone's folder of
its name deleted first, `RestorePlan`), the phone's others kept; an older build restoring
one lists json only. A 3.0 theme whose source photo is past `MAX_PICTURE_SIDE` exports with its portrait cut
as the source (`ThemeFilesManager.exportedLook`), so the pack imports.
