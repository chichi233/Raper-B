/* 话痨熊设置界面中英切换：只翻译界面文案，不改配置值、不改用户输入。
   任何动态写入的中文文案由 MutationObserver 捕获，在绘制前换成英文；
   切回中文时按保存的原文恢复，界面数据会同时按中文重新渲染。 */
(function () {
  "use strict";

  const EN = {
    // 顶栏与导航
    "话痨熊 · 设置": "Raper-B Typer · Settings",
    "话痨熊": "Raper-B Typer",
    "话痨熊 Typer": "Raper-B Typer",
    "最小化": "Minimize",
    "最大化": "Maximize",
    "还原": "Restore",
    "关闭到托盘": "Close to tray",
    "设置导航": "Settings navigation",
    "常规": "General",
    "模型": "Models",
    "历史": "History",
    "翻译": "Translate",
    "使用情况": "Usage",
    "词典": "Dictionary",
    "风格": "Appearance",
    "关于": "About",
    // 常规
    "能动嘴，就别动手": "Say it. Don't type it.",
    "按一下开始，再按一下结束并上字": "Press once to start, press again to finish and type",
    "听写": "Dictation",
    "快捷键": "Hotkey",
    "点右侧按键可重新录制": "Click the key on the right to re-record",
    "点击重新录制快捷键": "Click to record a new hotkey",
    "按键方式": "Activation mode",
    "按一下开始再按一下结束，或者按住才说话": "Press once to start and again to finish, or hold to talk",
    "点击切换": "Toggle",
    "按住说话": "Hold to talk",
    "输出风格": "Output style",
    "识别完的字怎么进到当前窗口": "How recognized text enters the active window",
    "短句": "Short text",
    "长句": "Long text",
    "识别语言": "Recognition language",
    "按你平时说的话来选": "Choose the language you usually speak",
    "中文": "Chinese",
    "自动": "Auto",
    "声音与提示": "Sound & feedback",
    "录音提示条": "Recording indicator",
    "鼠标在哪块屏，提示条就出现在哪块屏底部": "The indicator appears at the bottom of the screen where your pointer is",
    "提示条底部边距": "Indicator bottom margin",
    "提示条离屏幕底边多远": "Distance from the bottom edge of the screen",
    "录音时静音": "Mute while recording",
    "录音期间把系统声音静音，结束后恢复原状": "Mute system audio while recording and restore it afterward",
    "录音增益": "Input gain",
    "声音偏小时自动放大；本来够响就保持原样": "Automatically boost quiet input; leave loud input as it is",
    "音频提示音": "Audio cues",
    "开始和结束时各放一段 WAV 提示音": "Play a WAV cue when recording starts and stops",
    "开始提示音": "Start cue",
    "结束提示音": "Stop cue",
    "选一个 WAV 文件（留空则不响）": "Choose a WAV file (leave empty for silent)",
    "选择…": "Choose…",
    "试听": "Preview",
    "系统": "System",
    "界面语言": "Interface language",
    "切换后立即生效，默认中文": "Takes effect immediately. Defaults to Chinese",
    "开机自启动": "Launch at startup",
    "正在连接核心…": "Connecting to core…",
    "请稍候": "Please wait…",
    "听写开关": "Dictation",
    "启用听写": "Enable dictation",
    // 模型
    "模型与引擎": "Models & engines",
    "文件只存在这台电脑上，识别不上传": "Files stay on this computer. Recognition is never uploaded",
    "重新校验": "Recheck",
    "语音识别引擎": "Speech recognition engine",
    "正在扫描显卡，只列出推荐的一种引擎…": "Scanning your graphics card and showing only the recommended engine…",
    "识别模型": "Recognition models",
    "以下模型二选一即可": "Choose either model below",
    // 历史
    "你说过的每一句，都记在这里。点一下就能复制": "Every sentence you have spoken is saved here. Click one to copy it",
    "导出到数据目录的 exports 文件夹": "Export to the exports folder in the data directory",
    "导出 CSV": "Export CSV",
    "清空": "Clear",
    "保存历史": "Keep history",
    "选 30 天 / 7 天 / 24 小时，保存时立刻删除过期记录；之后每次启动和保存也会清理": "Choose 30 days, 7 days, or 24 hours. Expired entries are removed immediately on save, and also cleaned up at every startup and save",
    "永久保留": "Keep forever",
    "30 天": "30 days",
    "7 天": "7 days",
    "24 小时": "24 hours",
    "今天还没有记录。说一句话，它就会出现在这里。": "No entries yet today. Say something and it will appear here.",
    "加载更多": "Load more",
    // 使用情况
    "你动嘴省下的每一次敲键盘，都算在这里": "Every keystroke you save by speaking adds up here",
    "累计输入字数": "Total characters entered",
    "已使用天数": "Days used",
    "还没有记录": "No data yet",
    "每分钟字数": "Characters per minute",
    "使用次数": "Times used",
    "已使用时间": "Time used",
    "近 14 天字数": "Characters in the last 14 days",
    "最近 14 天还没有记录。": "No entries in the last 14 days.",
    // 翻译
    "说完一段话，自动交给翻译接口译成目标语言，再把译文打出去": "Finish speaking, send the text to the translation endpoint, then type out the translation",
    "启用翻译": "Enable translation",
    "关闭时翻译热键不生效，按主热键照常听写": "When off, the translation hotkey is disabled and the main hotkey still dictates normally",
    "翻译热键": "Translation hotkey",
    "单独一个键即可，默认右 Shift；按一下说、再按一下结束": "Use a single key, Right Shift by default. Press once to speak, again to finish",
    "点击重新录制翻译热键": "Click to record a new translation hotkey",
    "右 Shift": "Right Shift",
    "左 Shift": "Left Shift",
    "右 Ctrl": "Right Ctrl",
    "左 Ctrl": "Left Ctrl",
    "左 Alt": "Left Alt",
    "右 Alt": "Right Alt",
    "目标语言": "Target language",
    "译文要变成哪种语言": "The language to translate into",
    "英语": "English",
    "日语": "Japanese",
    "韩语": "Korean",
    "简体中文": "Simplified Chinese",
    "接口地址": "Endpoint",
    "本机或局域网里 OpenAI 兼容的对话接口，默认 LM Studio 的 1234 端口": "OpenAI-compatible chat endpoint on this computer or local network. Defaults to LM Studio on port 1234",
    "模型名": "Model name",
    "填接口里已加载的模型名；留空则由接口自己决定": "Enter a model loaded by the endpoint, or leave blank to let the endpoint choose",
    "例如 qwen2.5-7b-instruct": "e.g. qwen2.5-7b-instruct",
    "测试连接": "Test connection",
    "改了会自动保存；测试连接只发四个字，不会翻译你的内容。": "Changes are saved automatically. Testing sends only a short greeting and does not translate your content.",
    "译文会替换识别原文直接输出到当前窗口；接口没开、超时或报错时，自动改为输出识别原文，不会丢字。翻译结果同时记进历史，模式标为「translate」。": "The translation replaces the recognized text and is typed into the active window. If the endpoint is off, times out, or returns an error, the original recognized text is typed instead so nothing is lost. Translations are also saved to history with the mode marked “translate”.",
    // 词典
    "把常被写错的名字、术语加进来，听写就更准": "Add names and terms that are often misspelled to improve dictation accuracy",
    "已收录": "Added",
    "个热词": "hot words",
    "导入": "Import",
    "+ 添加热词": "+ Add hot words",
    "还没有热词。把常被写错的名字加进来试试。": "No hot words yet. Add names that are often misspelled.",
    // 风格
    "只改外观，不改功能": "Changes how the app looks, not how it works",
    "界面模式": "Interface mode",
    "浅色": "Light",
    "暗色": "Dark",
    "玻璃": "Glass",
    "浅色用亚克力、暗色用云母、玻璃用模糊，三种都是 Windows 自带的窗口材质。": "Light uses acrylic, Dark uses Mica, and Glass uses blur — all built-in Windows window materials.",
    // 关于
    "本地语音听写 · 全程离线，不上传一句话": "Local voice dictation · Fully offline, nothing is uploaded",
    "按住说话，松开上字。识别全程在本机完成，一句话也不上传。": "Hold to talk, release to type. Recognition runs entirely on this computer; not a single word is uploaded.",
    "开源工具与模型": "Open-source tools and models",
    "开源工具": "Open-source tool",
    "开源模型": "Open-source model",
    "开源字体": "Open-source font",
    "语音推理引擎 · v0.9.4 · Apache-2.0": "Speech inference engine · v0.9.4 · Apache-2.0",
    "本地语音识别模型 · Q4_K_M / Q8_0": "Local speech recognition model · Q4_K_M / Q8_0",
    "桌面应用框架 · Apache-2.0 / MIT": "Desktop application framework · Apache-2.0 / MIT",
    "窗口亚克力 / 云母材质 · MIT": "Window acrylic / Mica materials · MIT",
    "跨平台音频采集 · Apache-2.0": "Cross-platform audio capture · Apache-2.0",
    "得意黑 Smiley Sans": "Smiley Sans",
    "界面标题字体 · SIL OFL 1.1": "Display typeface for the interface · SIL OFL 1.1",
    "运行诊断": "Diagnostics",
    "探测引擎": "Probe engine",
    "退出话痨熊": "Quit Raper-B Typer",
    "点「运行诊断」会检查引擎、模型和各个目录。": "Click “Run diagnostics” to check the engine, models, and folders.",
    "诊断中…": "Running diagnostics…",
    "诊断失败，请看下方轻提示。": "Diagnostics failed. Check the toast notification.",
    // 弹窗
    "录制快捷键": "Record hotkey",
    "等待按键…": "Waiting for a key…",
    "按住组合键，再按一个主键…": "Hold the modifiers, then press a primary key…",
    "直接按下想用的组合键（如 Ctrl + Shift + F9），或单独按一下左 / 右 Ctrl、Shift、Alt；按 Esc 取消。": "Press the key combination you want (e.g. Ctrl + Shift + F9), or tap Left / Right Ctrl, Shift, or Alt alone; press Esc to cancel.",
    "空格": "Space",
    "回车": "Enter",
    "退格": "Backspace",
    "添加热词": "Add hot words",
    "例如：话痨熊、Rust、Kubernetes": "e.g. Raper-B Typer, Rust, Kubernetes",
    "一次可添加多个，用逗号、顿号或分号隔开。": "Add multiple words at once, separated by commas or semicolons.",
    "取消": "Cancel",
    "添加": "Add",
    // 动态短语
    "已保存": "Saved",
    "未设置": "Not set",
    "待命": "Standby",
    "正在听…": "Listening…",
    "收尾中…": "Finishing…",
    "识别中…": "Transcribing…",
    "已识别": "Recognized",
    "上字中…": "Typing…",
    "未运行": "Not running",
    "听写就绪": "Dictation ready",
    "听写已停用": "Dictation is off",
    "模型已从内存释放，打开右侧开关即可重新加载": "The model has been released from memory. Turn on the switch on the right to reload it.",
    "听写已停用，模型已从内存释放。打开下方「听写开关」即可重新加载。": "Dictation is off and the model has been released from memory. Turn on the Dictation switch below to reload it.",
    "模型未加载": "Model not loaded",
    "正在加载模型…": "Loading model…",
    "首次加载需要几秒钟，请稍候": "The first load takes a few seconds. Please wait.",
    "正在唤起后台听写服务": "Starting the background dictation service",
    "已切换为按住说话，热键立即生效": "Changed to hold-to-talk. The hotkey is active immediately.",
    "已切换为点击开始 / 结束，热键立即生效": "Changed to toggle start/stop. The hotkey is active immediately.",
    "输出风格已保存并重载": "Output style saved and reloaded.",
    "识别语言已保存": "Recognition language saved.",
    "界面语言已设为 English": "Interface language set to English.",
    "界面语言已设为中文": "Interface language set to Chinese.",
    "录音提示条已开启": "Recording indicator on.",
    "录音提示条已关闭": "Recording indicator off.",
    "提示条边距已保存": "Indicator margin saved.",
    "静音设置已保存": "Mute setting saved.",
    "录音增益设置已保存": "Input gain setting saved.",
    "音频提示音已开启，记得选好 WAV 文件": "Audio cues enabled. Remember to choose the WAV files.",
    "音频提示音已关闭": "Audio cues disabled.",
    "提示音已保存": "Cue saved.",
    "已选择提示音并保存": "Cue selected and saved.",
    "先选一个 WAV 文件": "Choose a WAV file first.",
    "放不出来：文件不存在或不是有效的 WAV": "Cannot play: the file does not exist or is not a valid WAV.",
    "正在试听…（再点一次可重新播放）": "Previewing… (click again to replay).",
    "历史保留期已保存，过期记录已清理": "History retention saved. Expired entries were removed.",
    "录制翻译热键": "Record translation hotkey",
    "按下想用作翻译的单个键…": "Press the single key to use for translation…",
    "用一个单键就好，不要加 Ctrl / Alt / Win": "Use a single key without Ctrl / Alt / Win.",
    "这个键不支持，换一个（推荐右 Shift 或 F9）": "This key is not supported. Try another (Right Shift or F9 recommended).",
    "删除这条": "Delete this entry",
    "点击复制全文": "Click to copy full text",
    "已删除这条历史": "Entry deleted.",
    "复制失败，请手动选中文字": "Copy failed. Select and copy the text manually.",
    "清空全部历史？清空后找不回来，建议先「导出 CSV」。": "Clear all history? This cannot be undone. Export CSV first if you want a copy.",
    "下载中": "Downloading",
    "已就绪": "Ready",
    "校验未通过": "Verification failed",
    "未下载": "Not downloaded",
    "当前可用": "Currently available",
    "下载": "Download",
    "下载中…": "Downloading…",
    "准备中…": "Preparing…",
    "启动下载…": "Starting download…",
    "校验中…": "Checking…",
    "扫描校验失败": "Scan verification failed",
    "已扫描校验成功": "Scan and verification complete",
    "没有推荐的引擎条目": "No recommended engine found.",
    "模型清单为空": "No models in the manifest.",
    "正在使用": "In use",
    "待使用": "Ready to use",
    "文件不符合清单": "File does not match manifest",
    "需下载": "Download required",
    "点这张卡切换使用": "Click this card to switch to it",
    "未发现可用显卡": "No compatible graphics card found",
    "只保留这一种引擎": "Only the recommended engine is shown",
    "正在下载引擎包…": "Downloading engine package…",
    "正在解压并校验，请稍候…": "Extracting and verifying. Please wait…",
    "移除": "Remove",
    "已加入热词": "Hot words added.",
    "一次可添加多个，用逗号、顿号或分号隔开。当前": "Add multiple words at once, separated by commas or semicolons. Currently",
    "这个文件里没找到词条（txt 每行一个，json 用数组或 words 字段）": "No entries found in this file (one per line for txt; an array or words field for json).",
    "翻译已开启，按翻译热键即可说话翻译": "Translation enabled. Use the translation hotkey to speak and translate.",
    "翻译已关闭": "Translation disabled.",
    "翻译接口地址已保存": "Translation endpoint saved.",
    "模型名已保存": "Model name saved.",
    "先填写翻译接口地址": "Enter the translation endpoint first.",
    "测试中…": "Testing…",
    "翻译接口连接正常": "Translation endpoint connected.",
    "未知原因": "Unknown reason",
    "已设置开机自启动": "Launch at startup enabled.",
    "已取消开机自启动": "Launch at startup disabled.",
    "退出话痨熊？听写服务会一并停止。": "Quit Raper-B Typer? The dictation service will also stop.",
    "正在给字": "Typing",
    "开始听写后这里会变成一本本书": "Start dictating and this will turn into books.",
    "今日": "Today",
    "今天": "Today",
    "开始提示音已保存": "Start cue saved.",
    "结束提示音已保存": "Stop cue saved.",
    // 显卡与引擎名
    "CPU 识别": "CPU recognition",
    "Vulkan 识别": "Vulkan recognition",
    "未发现可用显卡 → CPU 识别": "No compatible graphics card found → CPU recognition",
    "Vulkan 推理引擎": "Vulkan inference engine",
    "CPU 推理引擎": "CPU inference engine",
    "CUDA 12.4 推理引擎": "CUDA 12.4 inference engine",
    "CUDA 13.3 推理引擎": "CUDA 13.3 inference engine",
    // 模型名
    "Lite版 Q4": "Lite Q4",
    "标准版 Q8": "Standard Q8",
    // 使用情况 · 进度与单位
    "已输入整本": "Whole book typed",
    "快读完了": "Almost finished",
    "十分之一": "one tenth",
    "五分之一": "one fifth",
    "四分之一": "one quarter",
    "三分之一": "one third",
    "五分之二": "two fifths",
    "二分之一": "half",
    "五分之三": "three fifths",
    "三分之二": "two thirds",
    "四分之三": "three quarters",
    "五分之四": "four fifths",
    // 使用情况 · 书名
    "《红楼梦》": "Dream of the Red Chamber",
    "《金刚经》": "The Diamond Sutra",
    "《孙子兵法》": "The Art of War",
    "《菜根谭》": "Caigentan",
    "《变形记》": "The Metamorphosis",
    "《庄子》": "Zhuangzi",
    "《老人与海》": "The Old Man and the Sea",
    "《孟子》": "Mencius",
    "《诗经》": "The Book of Songs",
    "《边城》": "Border Town",
    "《彷徨》": "Wandering",
    "《世说新语》": "A New Account of the Tales of the World",
    "《人间失格》": "No Longer Human",
    "《骆驼祥子》": "Rickshaw Boy",
    "《中国小说史略》": "A Brief History of Chinese Fiction",
    "《百年孤独》": "One Hundred Years of Solitude",
    "《三国演义》": "Romance of the Three Kingdoms",
    "《金瓶梅》": "The Plum in the Golden Vase",
    "《西游记》": "Journey to the West",
    "《水浒传》": "Water Margin",
    // 使用情况 · 作者
    "曹雪芹": "Cao Xueqin",
    "鸠摩罗什 译": "Kumarajiva (trans.)",
    "孙武": "Sun Tzu",
    "洪应明": "Hong Yingming",
    "卡夫卡": "Franz Kafka",
    "庄周": "Zhuang Zhou",
    "海明威": "Ernest Hemingway",
    "孟轲": "Mencius",
    "佚名": "Anonymous",
    "沈从文": "Shen Congwen",
    "鲁迅": "Lu Xun",
    "刘义庆": "Liu Yiqing",
    "太宰治": "Osamu Dazai",
    "老舍": "Lao She",
    "奥威尔": "George Orwell",
    "马尔克斯": "García Márquez",
    "罗贯中": "Luo Guanzhong",
    "兰陵笑笑生": "Lanling Xiaoxiaosheng",
    "吴承恩": "Wu Cheng'en",
    "施耐庵": "Shi Nai'an"
  };

  const RULES = [
    // 带“ · ”的组合（状态、资源副标题、引擎健康信息等）；放最前，子串会递归交给下面的规则
    [/^([\s\S]+?)\s+·\s+([\s\S]+)$/, (t, m) => t(m[1]) + " · " + t(m[2])],

    // 使用情况 · 动态单位与进度
    [/^今日 ([\d,]+) 字$/, (t, m) => m[1] + " characters today"],
    [/^(\d+) 天$/, (t, m) => m[1] + (m[1] === "1" ? " day" : " days")],
    [/^从 ([\s\S]+) 开始$/, (t, m) => "Since " + m[1]],
    [/^0 分钟$/, () => "0 min"],
    [/^([\d.]+) 分钟$/, (t, m) => m[1] + " min"],
    [/^(\d+) 小时 (\d+) 分$/, (t, m) => m[1] + " hr " + m[2] + " min"],
    [/^([\d.]+)亿字$/, (t, m) => (Number(m[1]) * 100).toFixed(1) + "M chars"],
    [/^([\d.]+)万字$/, (t, m) => (Number(m[1]) * 10).toFixed(1) + "K chars"],
    [/^([\d,]+) 字$/, (t, m) => m[1] + " chars"],
    [/^([\d.]+) 本《红楼梦》$/, (t, m) => m[1] + " × Dream of the Red Chamber"],
    [/^([\s\S]+?) 为 1 本$/, (t, m) => t(m[1]) + " = 1 book"],
    [/^已输入 ([\d.]+)%$/, (t, m) => m[1] + "% typed"],
    [/^已输入 ([\s\S]+)$/, (t, m) => t(m[1]) + " typed"],

    // 引擎 / 模型的运行时报错
    [/^模型不可用: 模型目录 ([\s\S]+) 中未找到清单里的 GGUF 模型$/, (t, m) => "Model unavailable: no GGUF model from the manifest was found in " + m[1]],
    [/^引擎不可用: ([\s\S]+)$/, (t, m) => "Engine unavailable: " + t(m[1])],
    [/^模型不可用: ([\s\S]+)$/, (t, m) => "Model unavailable: " + t(m[1])],
    [/^([\s\S]+) → CPU 识别$/, (t, m) => t(m[1]) + " → CPU recognition"],

    // 材质切换
    [/^已切换为([\s\S]+?)模式（预览）$/, (t, m) => "Switched to " + t(m[1]) + " mode (preview)"],
    [/^已切换为([\s\S]+?)模式$/, (t, m) => "Switched to " + t(m[1]) + " mode"],

    // 常规页副标题与状态
    [/^按住 ([\s\S]+?) 说话，松开就上字$/, (t, m) => "Hold " + t(m[1]) + " to talk, release to type"],
    [/^按一下 ([\s\S]+?) 开始，再按一下结束并上字$/, (t, m) => "Press " + t(m[1]) + " to start, press again to finish and type"],
    [/^按 ([\s\S]+?) 随时说话$/, (t, m) => "Press " + t(m[1]) + " anytime to talk"],
    [/^最近一次上字：([\s\S]+)$/, (t, m) => "Last dictated: " + m[1]],
    [/^听写启动失败：([\s\S]+)$/, (t, m) => "Failed to start dictation: " + t(m[1])],
    [/^正在听写 · ([\s\S]+)$/, (t, m) => "Listening · " + t(m[1])],

    // 历史
    [/^共 (\d+) 条$/, (t, m) => m[1] + (m[1] === "1" ? " entry" : " entries")],
    [/^加载更多（还有 (\d+) 条）$/, (t, m) => "Load more (" + m[1] + " remaining)"],
    [/^已复制：([\s\S]+)$/, (t, m) => "Copied: " + m[1]],
    [/^已导出 (\d+) 条到 ([\s\S]+)$/, (t, m) => "Exported " + m[1] + " entries to " + m[2]],
    [/^已清空 (\d+) 条历史$/, (t, m) => "Cleared " + m[1] + " history entries."],
    [/^删除这条历史？\s*「([\s\S]+)」$/, (t, m) => "Delete this entry?\n“" + m[1] + "”"],

    // 热键录制与名称
    [/^翻译热键已改为 ([\s\S]+?)(，已生效)?$/, (t, m) => "Translation hotkey changed to " + t(m[1]) + (m[2] ? " · active" : "")],
    [/^快捷键已改为 ([\s\S]+?)(，已生效)?$/, (t, m) => "Hotkey changed to " + t(m[1]) + (m[2] ? " · active" : "")],
    [/^([\s\S]+?)（松开即设为快捷键；继续按其他键可组成组合键）$/, (t, m) => t(m[1]) + " (release to set, or keep holding and press another key to form a combo)"],
    [/^不可用：([\s\S]+)$/, (t, m) => "Unavailable: " + t(m[1])],

    // 词典
    [/^移除 ([\s\S]+)$/, (t, m) => "Remove " + m[1]],
    [/^已达上限 (\d+) 个$/, (t, m) => "Limit of " + m[1] + " reached"],
    [/^已达上限 (\d+) 个，可先移除不用的词$/, (t, m) => "Limit of " + m[1] + " reached. Remove some unused words first."],
    [/^已保存 (\d+) 个；有 (\d+) 个被丢弃（重复、过长或超过 (\d+) 个上限）$/, (t, m) => "Saved " + m[1] + " hot words; " + m[2] + " were skipped (duplicate, too long, or over the limit of " + m[3] + ")."],
    [/^一次可添加多个，用逗号、顿号或分号隔开。当前 (\d+) \/ (\d+) 个。$/, (t, m) => "Add multiple words at once, separated by commas or semicolons. Currently " + m[1] + " / " + m[2] + "."],
    [/^已移除 ([\s\S]+)$/, (t, m) => "Removed " + m[1]],
    [/^导入完成，现有 (\d+) 个热词$/, (t, m) => "Import complete. " + m[1] + " hot words saved."],
    [/^读不了这个文件：([\s\S]+)$/, (t, m) => "Could not read this file: " + t(m[1])],

    // 翻译设置
    [/^目标语言已保存：译成([\s\S]+)$/, (t, m) => "Target language saved: " + t(m[1])],
    [/^正在请求 ([\s\S]+?) …$/, (t, m) => "Requesting " + m[1] + "…"],
    [/^连接正常，模型回复：([\s\S]*)$/, (t, m) => "Connection OK. Model reply: " + m[1]],
    [/^连接失败：([\s\S]+)$/, (t, m) => "Connection failed: " + t(m[1])],

    // 模型与资源
    [/^模型目录：([\s\S]*)$/, (t, m) => "Model folder: " + m[1]],
    [/^本机显卡：([\s\S]+)$/, (t, m) => "Graphics card: " + t(m[1])],
    [/^保存到 ([\s\S]+)$/, (t, m) => "Saved to " + m[1]],
    [/^下载包 ([\s\S]+)$/, (t, m) => "Download package " + m[1]],
    [/^使用 ([\s\S]+)$/, (t, m) => "Use " + m[1]],
    [/^已切换为「([\s\S]+)」并正在重启引擎$/, (t, m) => "Switched to “" + m[1] + "” and restarting the engine."],
    [/^模型已下载并通过校验：([\s\S]+)$/, (t, m) => "Model downloaded and verified: " + m[1]],
    [/^下载失败：([\s\S]+)$/, (t, m) => "Download failed: " + t(m[1])],
    [/^引擎已下载并通过校验：([\s\S]+)$/, (t, m) => "Engine downloaded and verified: " + m[1]],
    [/^引擎下载失败：([\s\S]+)$/, (t, m) => "Engine download failed: " + t(m[1])],
    [/^下载引擎包 ([\s\S]+?)（(\d+)%）$/, (t, m) => "Engine package " + m[1] + " (" + m[2] + "%)"],
    [/^([\s\S]+?)（(\d+)%）$/, (t, m) => m[1] + " (" + m[2] + "%)"],

    // 诊断与运行信息
    [/^当前写入：([\s\S]+)$/, (t, m) => "Currently set: " + t(m[1])],
    [/^引擎在线：([\s\S]+)$/, (t, m) => "Engine online: " + t(m[1] + "")],
    [/^引擎不可达：([\s\S]+)$/, (t, m) => "Engine unreachable: " + t(m[1])],
    [/^模型数 (\d+)$/, (t, m) => m[1] + " models"],
    [/^端口 (\d+)$/, (t, m) => "port " + m[1]],
    [/^配置有告警：([\s\S]+)$/, (t, m) => "Configuration warnings: " + t(m[1])],
    [/^初始化失败：([\s\S]+)$/, (t, m) => "Initialization failed: " + t(m[1])],

    // 引擎不可用的常见后端原文（环境噪音也会被完整译出）
    [/^引擎不可用: 端口 (\d+) 已被其他服务占用；已停止自动启动，也不会向该服务发送录音。确认是可信的已有引擎后，用 `listen --reuse-external` 显式复用$/,
      (t, m) => "Engine unavailable: port " + m[1] + " is already in use by another service. Auto-start is paused and no audio will be sent to that service. If you trust the existing engine, reuse it explicitly with `listen --reuse-external`."],
    [/^引擎不可用: 端口 (\d+) 被占用，但无法确认它是不是话痨熊引擎$/,
      (t, m) => "Engine unavailable: port " + m[1] + " is in use, but it is not recognized as a Raper-B Typer engine."]
  ];

  let lang = "zh";
  let applying = false;
  const textState = new WeakMap();
  const attrState = new WeakMap();
  const ATTRS = ["title", "aria-label", "placeholder", "alt"];
  const SKIP_TAGS = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEXTAREA"]);
  const SKIP_TEXT_SELECTOR = ".hist-text,.hw-word";

  function trCore(core, depth) {
    if (Object.prototype.hasOwnProperty.call(EN, core)) return EN[core];
    if (depth < 7) {
      for (const [re, fn] of RULES) {
        const m = re.exec(core);
        if (m) {
          // 规则回调既有 t(m[1])（传捕获文本），也可能按下标取；两种都接住，避免把中文当数组下标取成空串。
          const out = fn((x) => tr(typeof x === "number" && m[x] !== undefined ? m[x] : String(x == null ? "" : x), depth + 1), m);
          if (out != null) return out;
        }
      }
    }
    return core;
  }

  function tr(value, depth) {
    if (lang !== "en" || value == null) return value;
    const str = String(value);
    if (!str || !/[\u3400-\u9fff]/.test(str)) return str;
    const lead = str.match(/^\s*/)[0];
    const trail = str.match(/\s*$/)[0];
    const core = str.slice(lead.length, str.length - trail.length);
    if (!core) return str;
    return lead + trCore(core, depth || 0) + trail;
  }

  function skipTextNode(node) {
    const el = node.parentElement;
    if (!el) return true;
    if (SKIP_TAGS.has(el.tagName)) return true;
    if (el.closest && el.closest(SKIP_TEXT_SELECTOR)) return true;
    return false;
  }

  function localizeTextNode(node) {
    if (skipTextNode(node)) return;
    const cur = node.nodeValue;
    if (cur == null) return;
    let st = textState.get(node);
    if (!st) { st = { src: cur, out: cur }; textState.set(node, st); }
    if (lang === "en") {
      if (cur !== st.out) st.src = cur;
      const out = tr(st.src);
      st.out = out;
      if (cur !== out) node.nodeValue = out;
    } else {
      if (cur === st.out) {
        if (st.src !== cur) node.nodeValue = st.src;
        st.out = st.src;
      } else {
        st.src = cur;
        st.out = cur;
      }
    }
  }

  function localizeAttr(el, name) {
    if (el.closest && el.closest(SKIP_TEXT_SELECTOR)) return; // 用户热词/历史原文的提示属性保持原样
    const cur = el.getAttribute(name);
    if (cur == null) return;
    let states = attrState.get(el);
    if (!states) { states = {}; attrState.set(el, states); }
    let st = states[name];
    if (!st) { st = { src: cur, out: cur }; states[name] = st; }
    if (lang === "en") {
      if (cur !== st.out) st.src = cur;
      const out = tr(st.src);
      st.out = out;
      if (cur !== out) el.setAttribute(name, out);
    } else {
      if (cur === st.out) {
        if (st.src !== cur) el.setAttribute(name, st.src);
        st.out = st.src;
      } else {
        st.src = cur;
        st.out = cur;
      }
    }
  }

  function localizeElementAttrs(el) {
    for (const name of ATTRS) {
      if (el.hasAttribute && el.hasAttribute(name)) localizeAttr(el, name);
    }
  }

  function localizeTree(root) {
    if (!root || applying) return;
    applying = true;
    try {
      if (root.nodeType === Node.TEXT_NODE) {
        localizeTextNode(root);
      } else {
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
        let n;
        const nodes = [];
        while ((n = walker.nextNode())) nodes.push(n);
        for (const node of nodes) localizeTextNode(node);
        if (root.nodeType === Node.ELEMENT_NODE) localizeElementAttrs(root);
        if (root.querySelectorAll) {
          const els = root.querySelectorAll("[title],[aria-label],[placeholder],[alt]");
          for (const el of els) localizeElementAttrs(el);
        }
      }
      if (root === document.body) document.title = lang === "en" ? EN["话痨熊 · 设置"] : "话痨熊 · 设置";
    } finally {
      applying = false;
    }
  }

  // 动态更新：应用代码写入中文后，在同一个微任务周期内换成英文，再交给浏览器绘制。
  const observer = new MutationObserver((records) => {
    let touched = false;
    for (const rec of records) {
      if (rec.type === "characterData") {
        const node = rec.target;
        if (skipTextNode(node)) continue;
        let st = textState.get(node);
        const cur = node.nodeValue;
        if (!st) { st = { src: cur, out: cur }; textState.set(node, st); touched = true; continue; }
        if (cur === st.out) continue; // 翻译层自己的写入
        st.src = cur;
        st.out = cur;
        touched = true;
      } else if (rec.type === "attributes") {
        const el = rec.target;
        const name = rec.attributeName;
        if (!ATTRS.includes(name)) continue;
        let states = attrState.get(el);
        if (!states) { states = {}; attrState.set(el, states); }
        let st = states[name];
        const cur = el.getAttribute(name);
        if (cur == null) continue;
        if (!st) { states[name] = { src: cur, out: cur }; touched = true; continue; }
        if (cur === st.out) continue;
        st.src = cur;
        st.out = cur;
        touched = true;
      } else if (rec.type === "childList") {
        if (rec.addedNodes && rec.addedNodes.length) touched = true;
      }
    }
    if (touched && lang === "en" && !applying) localizeTree(document.body);
  });

  function startObserver() {
    if (!document.body) return;
    observer.observe(document.body, {
      subtree: true, childList: true, characterData: true, attributes: true,
      attributeFilter: ATTRS
    });
  }

  function setLang(next) {
    const wanted = next === "en" ? "en" : "zh";
    if (document.body) localizeTree(document.body); // 把此前未登记的新节点收进原文表
    lang = wanted;
    document.documentElement.lang = lang === "en" ? "en" : "zh-CN";
    if (document.body) localizeTree(document.body);
    if (observer.takeRecords) observer.takeRecords();
  }

  function refresh() {
    if (document.body) localizeTree(document.body);
  }

  const api = {
    t: (value) => tr(value),
    setLang,
    getLang: () => lang,
    isEN: () => lang === "en",
    refresh
  };
  window.HLZ_I18N = api;

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => { startObserver(); localizeTree(document.body); });
  } else {
    startObserver();
    localizeTree(document.body);
  }
})();
