# 旁白自然度與音訊檢查

新版改用 **Microsoft HsiaoChen 台灣中文神經語音**，保留原始音高，將語速設定為原速的 96%。部分中英混讀改為中文解說，程式碼名稱仍保留在畫面中；句內標點、片段間停頓及章節間停頓也重新調整。

[新版影片](build/lang-syntax.mp4) · [18 秒旁白試聽](build/voice-preview.mp3)

## 比較同一句話

以下兩段使用相同文字，完成的 MP3 整合響度約為 **−21.5 LUFS**，彼此相差 0.1 LU，方便比較音色與語調。新版比較樣本的音量比成品旁白小。

- [原版：Hanhan Desktop](build/voice-before.mp3)
- [新版：HsiaoChenNeural](build/voice-after.mp3)

> 先看一個完整的詞條。sign 宣告孩子，phon 區塊用斜線包住音形。

比較參數見 [voice-comparison.json](build/voice-comparison.json)。原版完整影片與其交付紀錄保留於 [voice-original](build/voice-original)。

## 檢查結果與處理方式

原版 32 段 PCM 都沒有削波。整軌約 −22.54 LUFS，真峰值約 −0.37 dBTP；來源是 Hanhan Desktop 的 22.05 kHz 語音。這些量測未發現削波問題，因此本次優先更換合成音色與改善語調、停頓。自然度與電音感仍需透過聽感判斷，響度數字不代表自然度評分。

新版 32 段語音使用同一個聲音與設定，並保留每段的句子時間資訊。音訊處理包括片段起點 6 毫秒／終點 12 毫秒淡化，以及整軌雙次量測的響度正規化。本次實際採用線性增益，保留動態；沒有加入變調、時間拉伸、混響或降噪。

影片音軌統一輸出為 48 kHz、單聲道 AAC，設定碼率 192 kbps；服務回傳的原始語音為 24 kHz MP3。完成 MP4 實測 **−18.01 LUFS、−2.44 dBTP**，保留峰值餘裕。字幕、分鏡與章節時間依新音檔重新計算，影片長度為 **5 分 22 秒**。

- [原版分析](build/voice-original/audio-baseline.json)
- [32 段合成紀錄](build/speech-generation.json)
- [實際音量處理與是否保持時長](build/audio-mastering.json)
- [完成 MP4 的響度與真峰值](build/audio-final-loudness.json)
- [影音、字幕與來源核對](build/delivery-audit.json)

## 重製與資料範圍

[speech.py](speech.py) 僅將 [旁白 manifest](build/narration.json) 的文字及聲音設定交給 Microsoft 線上語音服務；本次已取得使用者明確同意。每個音檔均保存文字、設定與 SHA-256，避免混用舊聲音或舊稿。

聲音設定見 [voice.json](voice.json)，重製命令見 [展示說明](README.md#重製影片)。使用的語音列於 [Microsoft 官方語音支援文件](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-support?tabs=tts)，合成工具用法見 [edge-tts 專案](https://github.com/rany2/edge-tts)。
