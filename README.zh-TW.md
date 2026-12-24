[English](README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | **[免安裝試玩示範](https://nators-app.github.io/Caprica/demo/)**

# Caprica

**一種開放的互動小說格式：0 次 AI 呼叫、0 伺服器成本，也一定能玩到結局。**

一個 Caprica 故事就是一個宣告式檔案 `story.caprica.json`，裡面包含確定性的分鏡腳本、彼此隔離的脈絡圖，以及一本規則帳本。讀者不需要帳號、模型或伺服器，在瀏覽器裡離線就能玩到結局。擁有本機模型（Ollama、LM Studio、瀏覽器 WebGPU）或個人 API 金鑰的玩家可以開啟額外的場景，但故事本身從不依賴它們。本儲存庫中的驗證器會在套件發布之前證明這一點。

本儲存庫是 Caprica 中以 MIT 授權公開的部分：格式規範、安全驗證器、一個五語言範例故事，以及一個可以直接遊玩的網頁示範。

## 10 秒開始遊玩

開啟[示範頁面](https://nators-app.github.io/Caprica/demo/)，或是複製儲存庫後按兩下 `demo/index.html`。它只是一個沒有任何相依套件的 HTML 檔案，並透過內容安全政策（CSP）阻擋了所有網路請求。

在示範中你可以：

- 從兩個起點出發，把《深淵燈塔》玩到四種結局；
- 在遊玩過程中一鍵切換 English、한국어、日本語、简体中文與繁體中文；
- 在遊玩紀錄裡看到 SHA-256 擲骰、OX 線索判定與規則生效的完整過程；
- 預覽五語言在地化表格，並下載成可直接用 Excel 開啟的 CSV；
- 看到套件的 SHA-256 內容位址在你自己的瀏覽器裡完成驗證。

## 儲存庫內容

| 路徑 | 內容 |
| --- | --- |
| `docs/SPEC.md` | `caprica-story-v1` 與 `caprica-i18n-sheet-v1` 的規範、上限與錯誤碼 |
| `schema/` | 故事套件與在地化表格的 JSON Schema |
| `crates/caprica_validator` | 純 Rust 驗證器函式庫，以及命令列工具 `caprica-validate` |
| `examples/` | 一個完整的五語言故事及其在地化表格 |
| `demo/index.html` | 免安裝的網頁播放器 |
| `scripts/` | CI 使用的示範交叉檢查與儲存庫衛生檢查 |

## 故事如何運作

**確定性的分鏡腳本。** 故事是由分鏡與結局組成的圖。每個選項不是前往另一個分鏡，就是觸發一次判定。擲骰判定會對 `種子 | 故事 | 分鏡 | 選項 | 步數` 做 SHA-256 雜湊，因此只要種子與選擇相同，在任何執行環境中擲出的點數都相同。OX 判定只問一件事：玩家是否持有這些線索。

**隔離的脈絡圖。** 每個分鏡都是一個節點，只點名它自己用到的字串、屬性與線索。執行環境接上模型時，只把這個分鏡的資料交給模型，並用套件宣告的資料圍欄包起來。故事文字是資料，而不是給模型的指令。

**規則帳本。** 規則只需宣告一次，之後每一步都會執行。`gate` 規則會在條件滿足之前封鎖帶有指定標籤的選項。`redirect` 規則會在條件成立的那一刻把玩家轉到指定分鏡。條件是一棵很小的 JSON 語法樹，只能引用已宣告的屬性與線索。沒有運算式字串，沒有指令碼，也沒有 `eval`。

## 執行同一個故事的三種方式

| 層級 | 執行位置 | 需要什麼 | 增加什麼 |
| --- | --- | --- | --- |
| 1. 免安裝網頁分鏡 | 任何瀏覽器，一個 HTML 檔案 | 什麼都不需要。0 次 API 呼叫，0 台伺服器 | 完整的故事與所有結局 |
| 2. 瀏覽器 WebGPU | 玩家的瀏覽器 | 支援 WebGPU 的裝置，以及玩家自行下載的模型 | 選用的自由輸入場景，運算在玩家自己的裝置上完成 |
| 3. Caprica Studio 桌面版 | 玩家的電腦 | 玩家自己的 Ollama 或 LM Studio 模型，或自己的 API 金鑰（BYOK） | 更豐富的選用場景與創作工具 |

第 1 層不是試用版。選項可以標記為 `tier: 2` 或 `tier: 3`，但驗證器在檢查「每個起點都能抵達結局」時不會把這些選項算進去。必須仰賴模型才能完成的套件會被拒絕。

本儲存庫提供的是第 1 層。第 2 層與第 3 層由獨立的應用程式 Caprica Studio 提供。

## 用 Excel 翻譯故事

在地化只用一張表，欄位為 `key, context, en, ko, ja, zh-CN, zh-TW`，儲存為 CSV（UTF-8，含 BOM），所以用 Excel 開啟不會出現亂碼。如果你用 `.xlsx` 工作，請在驗證前另存為「CSV UTF-8」。

這張表受詞彙表鎖定。譯者可以改寫句子，但不能更動其中的機關：

- `{{user}}`、`{{stat.oil}}` 這類屬性鍵，以及 `{{clue.brass_key}}` 這類線索 ID，在每種語言中都必須原樣保留。
- `⟦P1⟧` 這類保護標記也必須原樣保留。
- 原文使用了鎖定詞彙的地方，譯文必須使用該語言對應的鎖定寫法。
- 儲存格不能以 `=`、`+`、`-` 或 `@` 開頭，否則試算表會把它當成公式執行。

```sh
# 從故事匯出表格
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --export-i18n sheet.csv

# 對照故事檢查翻譯後的表格
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --i18n sheet.csv

# 把表格寫回故事（產生一個帶有新內容位址的新檔案）
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --apply-i18n sheet.csv --out translated.caprica.json
```

## 驗證套件

```sh
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json
```

```
PASS  examples/abyss_lighthouse_5lang.caprica.json  (0 warnings)
  content_sha256  fc8b96bf4c904fb3d617e1c41d4c6543d191b0aafda2b32589d9d82e70bf9a70
  tier-1 proof    712 states explored, 4 endings reachable with 0 AI calls
    apprentice -> end_lost in 3 steps: shore/c_enter > hall/c_down > cave/c_voice:fail
    survivor -> end_lost in 3 steps: wreck/c_salvage > hall/c_down > cave/c_voice:fail
```

`caprica-validate` 會檢查套件是否符合以下條件：

- 不包含指令碼、HTML、URL 協定載荷、控制字元或原型污染鍵；
- 大小、巢狀深度、節點數、選項數與條件複雜度都在固定上限之內；
- 條件只使用白名單內的語法樹，並在燃料額度內求值；
- 內容與其 SHA-256 內容位址一致；
- 每種語言都完整保留了預留位置與鎖定詞彙；
- 為不可信文字宣告了資料圍欄，而且不要求必須使用模型；
- 每個起點只靠第 1 層選項就能抵達結局，而且不存在會讓玩家卡死的狀態。

最後一項不是簡單的檢查，而是證明。驗證器會走訪 `(分鏡, 屬性, 線索)` 的所有可達狀態，並為每個起點輸出它找到的最短通關路徑。

執行測試：`cargo test --workspace`。

## 創作者權利承諾

1. **故事屬於作者。** 創作者保留其故事 100% 的著作權。本儲存庫的 MIT 授權只適用於格式、驗證器與示範播放器，不適用於你的故事。以這種格式發布作品，不會讓我們取得任何權利。
2. **授權由作者決定。** 每個套件都有自己的 `license` 欄位。範例故事採用 CC-BY-4.0，是因為它的作者這樣選擇。
3. **套件是資料，不是程式。** `.caprica.json` 檔案裡不能包含程式碼：沒有指令碼，沒有標記語言，沒有運算式字串。執行環境沒有任何東西可以執行，所以故事無法在讀者的裝置上執行程式碼。
4. **格式始終開放。** 規範、Schema 與驗證器都以 MIT 授權公開。不透過我們，你也可以驗證、託管並遊玩自己的故事。
5. **不綁定任何模型或伺服器。** 因為每個故事都能在第 1 層完成，你的讀者不需要帳號、訂閱或 API 金鑰。

## Caprica Studio 核心創作者封測

Caprica Studio 是針對第 3 層的桌面創作與遊玩環境，目前正對小規模的創作者進行封測。

- 本機模型或 API 額度由你自己提供。Studio 不轉售模型使用權。
- 除非你自己發布，否則故事只會留在你的電腦上。
- 你可以自願選擇貢獻匿名化的判定校準評分卡，它記錄的是模型的裁決與規則帳本的吻合程度。此功能預設關閉，而且不包含任何故事內文。

如需申請，請[建立一個 Issue](https://github.com/nators-app/Caprica/issues)，標題寫 `Creator Beta`，並附上或描述一個已通過 `caprica-validate` 的套件。

## 本儲存庫不包含的內容

Caprica Studio 及其故事伺服器與判定校準引擎屬於專有部分，不在這裡公開。本儲存庫中的任何內容都不依賴它們：格式、驗證器與示範本身就是完整的。

## 授權

本儲存庫的內容以 [MIT 授權](LICENSE)發布。Copyright (c) 2026 nators-app。範例故事《深淵燈塔》依其套件中的宣告採用 CC-BY-4.0。
