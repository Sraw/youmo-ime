# 准确率

[← 说明首页](README.md)

拼音首选正确率（%），2026-12-28 测，开着相邻键纠错（App 默认如此）：

| | 主集 | 近期网页 | 聊天 | 对话 | 新词 |
|---|---|---|---|---|---|
| 只用 n-gram | 88.7 | 72.7 | 69.0 | 67.5 | 79.8 |
| 加句子模型（中档） | 90.7 | 76.5 | 71.6 | 71.0 | 79.0 |
| 加句子模型（高档） | 91.6 | 77.5 | 73.5 | 71.5 | 79.5 |

九键打主集 87.9%。英文每 25 个键按错一个时，73.8% 的错词能自动改对。

新键盘在聊天集上（只算每个键序只有一种拼法的句子，所以和上表不能直接比）：14 键 61.5%，按左右半边点时 66.2%（点得偏一点）到 67.7%（点得准，这两个数是 0.7 时测的）；小鹤双拼 18 键 63.6%、14 键 52.0%、九键 31.7%；九键全拼 54.0%。各键盘留下的句子不完全相同。

## Accuracy (English)

Pinyin top-1 (%), measured 2026-12-28 with neighbouring-key correction on (the app's default):

| | Main | Recent web | Chat | Dialog | New words |
|---|---|---|---|---|---|
| n-gram alone | 88.7 | 72.7 | 69.0 | 67.5 | 79.8 |
| with the small sentence model (the medium tier) | 90.7 | 76.5 | 71.6 | 71.0 | 79.0 |
| with the sentence models (the high tier) | 91.6 | 77.5 | 73.5 | 71.5 | 79.5 |

Nine keys, main set: 87.9%. English with one key in 25 slipping: 73.8% of slipped words corrected.

The new keyboards on the chat set (only sentences whose keys spell one reading, so not comparable with the table): 14 keys 61.5%, and 66.2% (taps a little off) to 67.7% (taps on target; these two measured at 0.7) when the tapped half of a key counts; 小鹤 shuangpin on 18 keys 63.6%, on 14 keys 52.0%, on nine keys 31.7%; nine-key pinyin 54.0%. Each keyboard keeps a slightly different set of sentences.
