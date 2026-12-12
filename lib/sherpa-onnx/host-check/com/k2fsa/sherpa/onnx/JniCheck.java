// host-check.sh's JVM side: recorded speech through the JNI the app calls, written as c-check.cc writes it through the
// C door, for the two to be compared byte for byte. Usage: JniCheck <voice dir> <silero model> <list.tsv> <out>
package com.k2fsa.sherpa.onnx;

import java.io.*;
import java.nio.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;

public class JniCheck {
    static final int RATE = 16000, CHUNK = 1600, WINDOW = 512, TAIL = RATE * 242 / 100;

    static float[] wav(String path) throws IOException {
        ByteBuffer b = ByteBuffer.wrap(Files.readAllBytes(Paths.get(path))).order(ByteOrder.LITTLE_ENDIAN);
        int at = 12;
        while (true) {
            String id = new String(b.array(), at, 4, StandardCharsets.US_ASCII);
            int size = b.getInt(at + 4);
            if (id.equals("data")) {
                float[] out = new float[size / 2];
                for (int i = 0; i < out.length; i++) out[i] = b.getShort(at + 8 + 2 * i) / 32768f;
                return out;
            }
            at += 8 + size + (size & 1);
        }
    }

    static String hex(float[] v) {
        StringBuilder s = new StringBuilder();
        for (int i = 0; i < v.length; i++) {
            if (i > 0) s.append(' ');
            s.append(String.format("%08x", Float.floatToRawIntBits(v[i])));
        }
        return s.toString();
    }

    static void segment(PrintStream out, String mode, String wav, int seg, OnlineRecognizerResult r) {
        out.print(mode + "\t" + wav + "\t" + seg + "\t" + r.text + "\t" + String.join(" ", r.tokens) + "\t"
            + hex(r.timestamps) + "\t" + String.join("\u001f", r.nbest) + "\t" + hex(r.nbestScores) + "\n");
    }

    public static void main(String[] a) throws Exception {
        System.loadLibrary("sherpa-onnx-jni");
        String dir = a[0];
        OnlineRecognizerConfig c = new OnlineRecognizerConfig();
        c.modelConfig.transducer.encoder = dir + "/encoder.ort";
        c.modelConfig.transducer.decoder = dir + "/decoder.ort";
        c.modelConfig.transducer.joiner = dir + "/joiner.ort";
        c.modelConfig.tokens = dir + "/tokens.txt";
        c.modelConfig.numThreads = 3;
        c.modelConfig.modelingUnit = "bpe";
        c.modelConfig.bpeVocab = dir + "/bpe.vocab";
        c.endpointConfig.rule2 = new EndpointRule(true, 1.2f, 0.0f);
        c.decodingMethod = "modified_beam_search";
        c.maxActivePaths = 16;
        c.hotwordsFile = dir + "/hotwords.txt";
        c.hotwordsScore = 1.5f;
        OnlineRecognizer rec = new OnlineRecognizer();
        long r = rec.newFromFile(c);
        if (r == 0) throw new IllegalStateException("no recognizer");

        VadModelConfig vc = new VadModelConfig();
        vc.sileroVadModelConfig.model = a[1];
        vc.sileroVadModelConfig.threshold = 0.35f;
        vc.sileroVadModelConfig.minSpeechDuration = 0.16f;
        vc.sileroVadModelConfig.windowSize = WINDOW;
        Vad vad = new Vad();
        long odds = vad.newFromFile(vc), flags = vad.newFromFile(vc);

        OnlineStream st = new OnlineStream();
        try (PrintStream out = new PrintStream(new FileOutputStream(a[3]), false, "UTF-8")) {
            for (String line : Files.readAllLines(Paths.get(a[2]), StandardCharsets.UTF_8)) {
                String[] f = line.split("\t", -1);
                String mode = f[0], path = f[1], name = Paths.get(path).getFileName().toString();
                float[] pcm = wav(path);
                if (mode.equals("vad")) {
                    vad.reset(odds);
                    vad.reset(flags);
                    float[] o = new float[pcm.length / WINDOW];
                    StringBuilder fl = new StringBuilder();
                    for (int i = 0; i < o.length; i++) {
                        float[] w = Arrays.copyOfRange(pcm, i * WINDOW, (i + 1) * WINDOW);
                        o[i] = vad.compute(odds, w);
                        vad.acceptWaveform(flags, w);
                        if (!vad.empty(flags)) vad.clear(flags);
                        fl.append(vad.isSpeechDetected(flags) ? '1' : '0');
                    }
                    out.print("vad\t" + name + "\t" + hex(o) + "\t" + fl + "\n");
                    continue;
                }
                long s = !f[3].isEmpty() ? rec.createStreamWithBlocked(r, f[2], f[3]) : rec.createStream(r, f[2]);
                int seg = 0;
                for (int at = 0; at < pcm.length; at += CHUNK) {
                    st.acceptWaveform(s, Arrays.copyOfRange(pcm, at, Math.min(pcm.length, at + CHUNK)), RATE);
                    while (rec.isReady(r, s)) rec.decode(r, s);
                    if (rec.isEndpoint(r, s)) {
                        segment(out, mode, name, seg++, rec.getResult(r, s));
                        rec.reset(r, s);
                    }
                }
                st.acceptWaveform(s, new float[TAIL], RATE);
                st.inputFinished(s);
                while (rec.isReady(r, s)) rec.decode(r, s);
                segment(out, mode, name, seg, rec.getResult(r, s));
                st.delete(s);
            }
        }
        vad.delete(odds);
        vad.delete(flags);
        rec.delete(r);
    }
}
