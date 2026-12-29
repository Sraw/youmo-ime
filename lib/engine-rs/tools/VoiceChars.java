// Writes core/src/voice/chars.rs: the UTF-16 units VoiceRerank and VoiceEdits ask Character.getType about, as ranges,
// from the JVM that runs it.
// java tools/VoiceChars.java > core/src/voice/chars.rs
import java.util.function.IntPredicate;

public class VoiceChars {
    static int n;

    static String ranges(IntPredicate in) {
        return ranges(in, 0xFFFF);
    }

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

    public static void main(String[] args) {
        IntPredicate punctuation = c -> {
            int t = Character.getType((char) c);
            return t == Character.CONNECTOR_PUNCTUATION || t == Character.DASH_PUNCTUATION || t == Character.START_PUNCTUATION
                || t == Character.END_PUNCTUATION || t == Character.INITIAL_QUOTE_PUNCTUATION
                || t == Character.FINAL_QUOTE_PUNCTUATION || t == Character.OTHER_PUNCTUATION;
        };
        IntPredicate joining = c -> {
            int t = Character.getType((char) c);
            return t == Character.FORMAT || t == Character.NON_SPACING_MARK || t == Character.ENCLOSING_MARK;
        };
        System.out.println("// SPDX-License-Identifier: LGPL-2.1-or-later");
        System.out.println("// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors");
        System.out.println();
        System.out.println("// Written by tools/VoiceChars.java on Java " + System.getProperty("java.version") + ": do not edit.");
        System.out.println();
        String p = ranges(punctuation);
        System.out.println("/// Java's seven punctuation categories' UTF-16 units, as inclusive ranges in order.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static PUNCTUATION: [(u16, u16); " + n + "] = [" + p + "\n];");
        System.out.println();
        String j = ranges(joining);
        System.out.println("/// `Character.getType` FORMAT, NON_SPACING_MARK or ENCLOSING_MARK: units a Backspace does not take alone.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static JOINING: [(u16, u16); " + n + "] = [" + j + "\n];");
        System.out.println();
        String h = ranges(c -> Character.UnicodeScript.of(c) == Character.UnicodeScript.HAN, 0x10FFFF);
        System.out.println("/// Regex's `\\p{IsHan}`: the Han script's code points.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static HAN: [(u32, u32); " + n + "] = [" + h + "\n];");
    }
}
