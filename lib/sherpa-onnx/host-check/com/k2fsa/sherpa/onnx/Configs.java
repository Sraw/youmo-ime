// The Kotlin API's config and result classes as the JNI reads and writes them (kotlin-api/), for host-check.sh's JVM side:
// the same field names and types, filled by JniCheck as VoiceEngine fills them.
package com.k2fsa.sherpa.onnx;

class FeatureConfig {
    public int sampleRate = 16000;
    public int featureDim = 80;
    public float dither = 0.0f;
}

class EndpointRule {
    public boolean mustContainNonSilence;
    public float minTrailingSilence;
    public float minUtteranceLength;

    EndpointRule(boolean must, float trailing, float length) {
        mustContainNonSilence = must;
        minTrailingSilence = trailing;
        minUtteranceLength = length;
    }
}

class EndpointConfig {
    public EndpointRule rule1 = new EndpointRule(false, 2.4f, 0.0f);
    public EndpointRule rule2 = new EndpointRule(true, 1.4f, 0.0f);
    public EndpointRule rule3 = new EndpointRule(false, 0.0f, 20.0f);
}

class QnnConfig {
    public String backendLib = "";
    public String contextBinary = "";
    public String systemLib = "";
}

class OnlineTransducerModelConfig {
    public String encoder = "";
    public String decoder = "";
    public String joiner = "";
    public QnnConfig qnnConfig = new QnnConfig();
}

class OnlineModelConfig {
    public OnlineTransducerModelConfig transducer = new OnlineTransducerModelConfig();
    public String tokens = "";
    public int numThreads = 1;
    public boolean debug = false;
    public String provider = "cpu";
    public String modelType = "";
    public String modelingUnit = "";
    public String bpeVocab = "";
}

class OnlineRecognizerConfig {
    public FeatureConfig featConfig = new FeatureConfig();
    public OnlineModelConfig modelConfig = new OnlineModelConfig();
    public EndpointConfig endpointConfig = new EndpointConfig();
    public boolean enableEndpoint = true;
    public String decodingMethod = "greedy_search";
    public int maxActivePaths = 4;
    public String hotwordsFile = "";
    public float hotwordsScore = 1.5f;
    public String ruleFsts = "";
    public String ruleFars = "";
    public float blankPenalty = 0.0f;
}

class OnlineRecognizerResult {
    final String text;
    final String[] tokens;
    final float[] timestamps;
    final float[] ysProbs;
    final String[] nbest;
    final float[] nbestScores;

    OnlineRecognizerResult(String text, String[] tokens, float[] timestamps, float[] ysProbs, String[] nbest,
                           float[] nbestScores) {
        this.text = text;
        this.tokens = tokens;
        this.timestamps = timestamps;
        this.ysProbs = ysProbs;
        this.nbest = nbest;
        this.nbestScores = nbestScores;
    }
}

class SileroVadModelConfig {
    public String model = "";
    public float threshold = 0.5f;
    public float minSilenceDuration = 0.25f;
    public float minSpeechDuration = 0.25f;
    public int windowSize = 512;
    public float maxSpeechDuration = 5.0f;
}

class VadModelConfig {
    public SileroVadModelConfig sileroVadModelConfig = new SileroVadModelConfig();
    public int sampleRate = 16000;
    public int numThreads = 1;
    public String provider = "cpu";
    public boolean debug = false;
}

class OnlineRecognizer {
    native long newFromFile(OnlineRecognizerConfig config);
    native void delete(long ptr);
    native long createStream(long ptr, String hotwords);
    native long createStreamWithBlocked(long ptr, String hotwords, String blocked);
    native boolean isReady(long ptr, long stream);
    native void decode(long ptr, long stream);
    native boolean isEndpoint(long ptr, long stream);
    native void reset(long ptr, long stream);
    native OnlineRecognizerResult getResult(long ptr, long stream);
}

class OnlineStream {
    native void acceptWaveform(long ptr, float[] samples, int sampleRate);
    native void inputFinished(long ptr);
    native void delete(long ptr);
}

class Vad {
    native long newFromFile(VadModelConfig config);
    native void delete(long ptr);
    native void acceptWaveform(long ptr, float[] samples);
    native float compute(long ptr, float[] samples);
    native boolean empty(long ptr);
    native void clear(long ptr);
    native boolean isSpeechDetected(long ptr);
    native void reset(long ptr);
}
