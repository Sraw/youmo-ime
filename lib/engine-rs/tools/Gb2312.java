// Writes core/src/learn/gb2312.rs: the BMP characters GB2312's encoder takes (Simplifier's canEncode), from the JVM
// that runs it: the unified ideographs as a bitmap, the rest as ranges.
// java tools/Gb2312.java > core/src/learn/gb2312.rs
import java.nio.charset.Charset;
import java.nio.charset.CharsetEncoder;

public class Gb2312 {
    static final int HAN_FROM = 0x4E00;
    static final int HAN_TO = 0x9FFF;

    public static void main(String[] args) {
        CharsetEncoder encoder = Charset.forName("GB2312").newEncoder();
        StringBuilder ranges = new StringBuilder();
        long[] han = new long[(HAN_TO - HAN_FROM + 1 + 63) / 64];
        int n = 0;
        int start = -1;
        for (int c = 0; c <= 0x10000; c++) {
            boolean in = c < 0x10000 && !Character.isSurrogate((char) c) && encoder.canEncode(String.valueOf((char) c));
            if (in && c >= HAN_FROM && c <= HAN_TO) {
                han[(c - HAN_FROM) / 64] |= 1L << ((c - HAN_FROM) % 64);
                in = false;
            }
            if (in && start < 0) start = c;
            if (!in && start >= 0) {
                ranges.append(n % 6 == 0 ? "\n    " : " ").append(String.format("(0x%X, 0x%X),", start, c - 1));
                n++;
                start = -1;
            }
        }
        StringBuilder bits = new StringBuilder();
        for (int i = 0; i < han.length; i++) bits.append(i % 5 == 0 ? "\n    " : " ").append(String.format("0x%016X,", han[i]));
        System.out.println("// SPDX-License-Identifier: LGPL-2.1-or-later");
        System.out.println("// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors");
        System.out.println();
        System.out.println("// Written by tools/Gb2312.java on Java " + System.getProperty("java.version") + ": do not edit.");
        System.out.println();
        System.out.println("/// GB2312's characters outside U+" + Integer.toHexString(HAN_FROM).toUpperCase() + " to U+"
            + Integer.toHexString(HAN_TO).toUpperCase() + ", as inclusive ranges in order.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static RANGES: [(u16, u16); " + n + "] = [" + ranges + "\n];");
        System.out.println();
        System.out.println("pub(super) const HAN_FROM: u16 = 0x" + Integer.toHexString(HAN_FROM).toUpperCase() + ";");
        System.out.println();
        System.out.println("/// GB2312's ideographs from [HAN_FROM], a bit each, the lowest first.");
        System.out.println("#[rustfmt::skip]");
        System.out.println("pub(super) static HAN: [u64; " + han.length + "] = [" + bits + "\n];");
    }
}
