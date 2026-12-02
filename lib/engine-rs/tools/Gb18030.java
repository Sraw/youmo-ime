// Writes core/src/text/gb18030.rs: GB18030's two-byte codes and its four-byte codes in the BMP as the JVM that runs
// it decodes them (the word lists' charset, WordLists.GB18030): the two-byte ones a table, the four-byte ones runs.
// java tools/Gb18030.java > core/src/text/gb18030.rs
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CodingErrorAction;

public class Gb18030 {
    // first byte 0x81-0xFE, second 0x40-0x7E or 0x80-0xFE
    static final int TRAILS = 190;
    // first byte 0x81-0x84, then 0x30-0x39, 0x81-0xFE, 0x30-0x39
    static final int FOUR = 4 * 10 * 126 * 10;

    static CharsetDecoder decoder = Charset.forName("GB18030").newDecoder()
        .onMalformedInput(CodingErrorAction.REPORT).onUnmappableCharacter(CodingErrorAction.REPORT);

    // the one BMP character the bytes decode to, else -1
    static int one(byte... bytes) {
        try {
            String s = decoder.reset().decode(ByteBuffer.wrap(bytes)).toString();
            return s.length() == 1 ? s.charAt(0) : -1;
        } catch (CharacterCodingException e) {
            return -1;
        }
    }

    public static void main(String[] args) {
        StringBuilder two = new StringBuilder();
        int n = 0;
        for (int b1 = 0x81; b1 <= 0xFE; b1++) {
            for (int b2 = 0x40; b2 <= 0xFE; b2++) {
                if (b2 == 0x7F) continue;
                int c = one((byte) b1, (byte) b2);
                if (c < 0) throw new IllegalStateException("no character for " + Integer.toHexString(b1) + " " + Integer.toHexString(b2));
                two.append(n % 16 == 0 ? "\n    " : " ").append(c).append(',');
                n++;
            }
        }
        StringBuilder runs = new StringBuilder();
        int count = 0;
        int prev = -2;
        int end = 0;
        for (int i = 0; i < FOUR; i++) {
            int c = one((byte) (0x81 + i / 12600), (byte) (0x30 + i / 1260 % 10), (byte) (0x81 + i / 10 % 126), (byte) (0x30 + i % 10));
            if (c < 0) break;
            if (c != prev + 1) {
                runs.append(count % 6 == 0 ? "\n    " : " ").append(String.format("(%d, 0x%04X),", i, c));
                count++;
            }
            prev = c;
            end = i + 1;
        }
        for (int i = end; i < FOUR; i++) {
            if (one((byte) (0x81 + i / 12600), (byte) (0x30 + i / 1260 % 10), (byte) (0x81 + i / 10 % 126), (byte) (0x30 + i % 10)) >= 0) {
                throw new IllegalStateException("a four-byte BMP code past the last run's end: " + i);
            }
        }
        System.out.println("// SPDX-License-Identifier: LGPL-2.1-or-later");
        System.out.println("// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors");
        System.out.println();
        System.out.println("// Written by tools/Gb18030.java on Java " + System.getProperty("java.version") + " (" + Charset.forName("GB18030").aliases() + "): do not edit.");
        System.out.println();
        System.out.println("/// Each two-byte code's character, by (first - 0x81) * 190 + the second's place in 0x40-0x7E, 0x80-0xFE.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static TWO: [u16; " + n + "] = [" + two + "\n];");
        System.out.println();
        System.out.println("/// Four-byte codes below " + end + " (their linear index from 81 30 81 30) map to the BMP in runs: (first index, its character).");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static FOUR_RUNS: [(u32, u16); " + count + "] = [" + runs + "\n];");
        System.out.println();
        System.out.println("pub(super) const FOUR_END: u32 = " + end + ";");
    }
}
