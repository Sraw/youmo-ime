// Writes core/src/text/letters.rs: Character.isLetter's code points as ranges, from the JVM that runs it.
// java tools/Letters.java > core/src/text/letters.rs
public class Letters {
    public static void main(String[] args) {
        StringBuilder out = new StringBuilder();
        int n = 0;
        int start = -1;
        for (int c = 0; c <= 0x110000; c++) {
            boolean letter = c <= 0x10FFFF && Character.isLetter(c);
            if (letter && start < 0) start = c;
            if (!letter && start >= 0) {
                out.append(n % 6 == 0 ? "\n    " : " ").append(String.format("(0x%X, 0x%X),", start, c - 1));
                n++;
                start = -1;
            }
        }
        System.out.println("// SPDX-License-Identifier: LGPL-2.1-or-later");
        System.out.println("// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors");
        System.out.println();
        System.out.println("// Written by tools/Letters.java on Java " + System.getProperty("java.version") + ": do not edit.");
        System.out.println();
        System.out.println("/// `Character.isLetter`'s code points, as inclusive ranges in order.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static LETTERS: [(u32, u32); " + n + "] = [" + out + "\n];");
    }
}
