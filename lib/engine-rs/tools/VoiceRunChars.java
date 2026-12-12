// Writes voice/src/chars.rs: the Java character questions youmo-voice asks beyond core's, from the JVM that runs it.
// java tools/VoiceRunChars.java > voice/src/chars.rs
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

public class VoiceRunChars {
    static int n;

    static String ranges(IntPredicate in, int last) {
        StringBuilder out = new StringBuilder();
        n = 0;
        int start = -1;
        for (int c = 0; c <= last + 1; c++) {
            boolean yes = c <= last && in.test(c);
            if (yes && start < 0) start = c;
            if (!yes && start >= 0) {
                out.append(n % 6 == 0 ? "\n    " : " ").append(String.format("(0x%X, 0x%X),", start, c - 1));
                n++;
                start = -1;
            }
        }
        return out.toString();
    }

    static String pairs(IntUnaryOperator map) {
        StringBuilder out = new StringBuilder();
        n = 0;
        for (int c = 0; c <= 0xFFFF; c++) {
            int m = map.applyAsInt(c);
            if (m == c) continue;
            out.append(n % 6 == 0 ? "\n    " : " ").append(String.format("(0x%X, 0x%X),", c, m));
            n++;
        }
        return out.toString();
    }

    public static void main(String[] args) {
        System.out.println("// SPDX-License-Identifier: LGPL-2.1-or-later");
        System.out.println("// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors");
        System.out.println();
        System.out.println("// Written by tools/VoiceRunChars.java on Java " + System.getProperty("java.version") + ": do not edit.");
        System.out.println();
        String l = ranges(c -> Character.UnicodeScript.of(c) == Character.UnicodeScript.LATIN, 0x10FFFF);
        System.out.println("/// Regex's `\\p{IsLatin}`: the Latin script's code points.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(crate) static LATIN: [(u32, u32); " + n + "] = [" + l + "\n];");
        System.out.println();
        String u = pairs(c -> Character.toUpperCase((char) c));
        System.out.println("/// `Char.uppercaseChar`, where it is not the unit itself.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(crate) static UPPER: [(u16, u16); " + n + "] = [" + u + "\n];");
        System.out.println();
        String w = pairs(c -> Character.toLowerCase((char) c));
        System.out.println("/// `Char.lowercaseChar`, where it is not the unit itself.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(crate) static LOWER: [(u16, u16); " + n + "] = [" + w + "\n];");
    }
}
