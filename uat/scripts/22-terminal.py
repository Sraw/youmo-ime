"""uat/22-terminal.md. The cases are asserted on the JVM (TerminalUatTest, the host's cargo tests) or made by hand in
Termux, whose bytes a script cannot read back without run-as on its debug build."""
from uat import case

case("TM-01", needs="jvm:TerminalUatTest.anOpeningBracketGoesInAlone")(lambda d: None)
case("TM-02", needs="jvm:TerminalUatTest.undoAndRedoSendNoCtrlZ、TerminalUatTest.aCopySwipeSaysNothingCanBeSelected")(lambda d: None)
case("TM-03", needs="jvm:TerminalUatTest.pasteTypesTheClipIn")(lambda d: None)
case("TM-04", needs="jvm:TerminalUatTest.aTerminalIsKeptFromLearning、CapabilityFlagsTest.aTerminalIsOneAndLearnsNothing")(lambda d: None)
case("TM-05", needs="jvm:CapabilityFlagsTest.aTerminalIsOneAndLearnsNothing")(lambda d: None)
case("TM-06", needs="manual:Termux 里 cat 存下收到的字节，对拼音、双拼、五笔、笔画、手写、英文、符号、回车退格空格")(lambda d: None)
case("TM-07", needs="manual:Termux 里 cat 存下方向键、|< >|、空格滑动发的转义序列")(lambda d: None)
case("TM-08", needs="manual:Termux 里打拼音时转屏、悬浮键盘打字")(lambda d: None)
case("TM-09", needs="manual:ConnectBot 的 local 主机里打中文、半角逗号、回车")(lambda d: None)
case("TM-10", needs="jvm:TerminalUatTest.linesAreNotPastedIn、TerminalUatTest.theBarsClipOfLinesIsNotPastedIn")(lambda d: None)
case("TM-11", needs="jvm:TerminalUatTest.voiceComposesNothingInATerminal")(lambda d: None)
case("TM-12", needs="jvm:CapabilityFlagsTest.onlyAPasswordAUrlAnEmailOrATerminalKeepsWordHintsOut")(lambda d: None)
case("TM-14", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TerminalHarness 的 marksAreHalfWidthAndABracketGoesInAlone")(lambda d: None)
