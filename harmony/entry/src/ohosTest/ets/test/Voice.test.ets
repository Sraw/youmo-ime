import { hilog } from '@kit.PerformanceAnalysisKit';
import { describe, it, expect, TestType } from '@ohos/hypium';
import { voiceLibraries } from 'libyoumo_voice.so';

// the voice library loads in the app's process, its C and C++ libraries linked as built (tools/build-voice.sh)
export default function voiceTest() {
  describe('Voice', () => {
    it('loads_with_its_libraries', TestType.FUNCTION, () => {
      const said = voiceLibraries();
      hilog.info(0x5970, 'youmo', 'voice: %{public}s', said);
      expect(said.startsWith('sherpa-onnx 1.13.8, onnxruntime 1.30.0, ggml CPU: ')).assertTrue();
    });
  });
}
