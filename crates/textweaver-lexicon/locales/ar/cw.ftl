### CW (Morse code): the speech engine, practice, and keying.

## Beta 4: CW (Morse code) as a speech engine.
cw-sending = CW: { $text }
cw-speed = سرعة الأحرف { $wpm }، والسرعة الفعلية { $effective } كلمة في الدقيقة.
cw-skipped =
    { $count ->
        [one] حرف واحد لم يُرسل بشفرة مورس.
       *[other] { $count } من الأحرف لم تُرسل بشفرة مورس.
    }

## Beta 4: CW practice (Koch method, random drills, copy checking).
cw-practice-koch-start = درس كوخ { $lesson } من { $total }، { $count } حرفًا، الجديد: { $new }.
cw-practice-characters-start = أحرف عشوائية، { $groups } مجموعات.
cw-practice-words-start = كلمات عشوائية، { $groups } مجموعات.
cw-practice-group = المجموعة { $n } من { $groups }.
cw-practice-again = مرة أخرى، المجموعة { $n } من { $groups }.
cw-practice-perfect = { $correct } من { $total }، كلها صحيحة.
cw-practice-score = { $correct } من { $total }. الأخطاء: { $missed }. المرسل: { $sent }.
cw-practice-wrong = { $sent } كُتب { $typed }
cw-practice-missing = { $sent } لم يُنسخ
cw-practice-extra = { $typed } زائد
cw-practice-round = الجولة: { $correct } من { $total }، { $percent } بالمئة.
cw-practice-added = الدرس { $lesson }: أضيف { $new }.
cw-practice-not-yet = { $threshold } بالمئة تضيف الحرف التالي.
cw-practice-all-learned = تم تعلم كل الأحرف.
cw-practice-stopped = توقف التمرين.
cw-practice-unavailable = لم يبدأ محرك CW، لذا لا يمكن للتمرين الإرسال.
cw-char-period = نقطة
cw-char-comma = فاصلة
cw-char-equals = يساوي
cw-char-slash = شرطة مائلة
cw-char-question = علامة استفهام

## Beta 4: CW keying, Morse code typed with a key or paddle. $key is a
## key name, $name a MIDI input's name.
cw-keying-on = الإبراق بـCW يعمل. أبرق بشفرة مورس لتكتب.
cw-keying-off = الإبراق بـCW متوقف.
cw-keying-listening = الإبراق بـCW: يستمع إلى { $name }.
cw-keying-midi-failed = تعذر فتح { $name }: { $error }. توقف بعد { $seconds } ثانية. أوقف الإبراق وشغّله لتجرب من جديد.
cw-keying-no-midi = لا مداخل MIDI. سيستمع الإبراق حين يتصل أحدها.
cw-keying-midi-not-in-build = MIDI غير موجود في هذه النسخة من { -brand }.
cw-keying-no-sidetone = لا نغمة مراقبة: { $error } يستمر الإبراق من دونها؛ استخدم نغمة المراقبة في المحوّل أو جهاز الراديو.
cw-keying-unknown = ليس حرفًا من شفرة مورس.
cw-keying-erased = إشارة الخطأ: مُحي { $text }.
cw-keying-nothing-erased = إشارة الخطأ: لا شيء مُبرَق لمحوه.
cw-keying-nothing-to-backspace = Backspace: لا شيء مُبرَق لمحوه.
cw-keying-rsvp-on = العرض السريع يُظهر الكلمات التي تبرقها.

## Beta 7: the MIDI input keying listens to, chosen in Settings or found
## by itself. $name is an input's name (or the name saved for it), $seconds
## the limit in seconds, $error the system's words, $count a number of
## inputs.
cw-midi-waiting = غير متصل: { $name }. سيستخدمه الإبراق حين يتصل.
cw-midi-left = انقطع اتصال { $name }. سيستخدمه الإبراق ثانية حين يعود.
cw-midi-slow = لا رد بعد من { $name }. الانتظار حتى { $seconds } ثانية.
cw-midi-retrying = لم يُفتح { $name } بعد. المحاولة مستمرة حتى { $seconds } ثانية في المجموع.
cw-midi-no-answer = توقف انتظار { $name }: لا رد خلال { $seconds } ثانية. تأكد من أنه يعمل وفي النطاق. سيستمع الإبراق إن ردّ.
cw-midi-will-not-open = تعذر فتح { $name }. هو في القائمة لكن النظام لا يفتحه. توقف بعد { $seconds } ثانية. تأكد من أنه يعمل وفي النطاق، أو افصله ثم صِله من جديد. ثم أوقف الإبراق وشغّله.
cw-midi-skipped = لم يُفتح { $name } بعد { $seconds } ثانية. إن كان محوّل مفتاحك، فاختره في الإعدادات تحت شفرة مورس.
cw-midi-ambiguous = { $count } من مداخل MIDI تطابق { $name }. اختر أحدها في الإعدادات تحت شفرة مورس.
cw-midi-narrowed = اتصل محوّل المفتاح. أُغلق من مداخل MIDI الأخرى: { $count }.
cw-midi-list-failed = تعذر سرد مداخل MIDI: { $error }. المحاولة من جديد لمدة { $seconds } ثانية.
cw-midi-list-no-answer = لا رد عند سرد مداخل MIDI. المحاولة من جديد لمدة { $seconds } ثانية.
cw-midi-list-gave-up = تعذر سرد مداخل MIDI: { $error }. توقف بعد { $seconds } ثانية. أوقف الإبراق وشغّله لتجرب من جديد.
cw-midi-list-gave-up-no-answer = تعذر سرد مداخل MIDI: لا رد خلال { $seconds } ثانية. أوقف الإبراق وشغّله لتجرب من جديد.
cw-midi-no-thread = تعذر بدء الإبراق عبر MIDI: { $error }. أوقف الإبراق وشغّله لتجرب من جديد.
# A label in the settings list: an input saved but not connected now.
cw-midi-choice-not-connected = غير متصل، { $name }
# A label in the settings list: one of several inputs that share a name.
cw-midi-choice-numbered = { $name }، { $n } من { $count }
## Beta 7: the keying sidetone follows the sound device. $seconds is how
## long it tries to open the device again, in all.
cw-sidetone-restarted = أُعيد تشغيل نغمة المراقبة: تغير الجهاز.
cw-sidetone-silent = نغمة المراقبة صامتة: جهاز الصوت غير جاهز. يستمر الإبراق في الكتابة. المحاولة مستمرة { $seconds } ثانية.
cw-sidetone-back = عادت نغمة المراقبة.
cw-sidetone-gave-up = نغمة المراقبة متوقفة: جهاز الصوت لم يجهز خلال { $seconds } ثانية. يستمر الإبراق في الكتابة. أوقف الإبراق وشغّله لتجرب من جديد.
## Beta 7: what keys Morse code (keyboard keys, mouse buttons, MIDI).
## $error is the system's words, $seconds a time limit, $name a key name
## such as KeyZ, $source one of the cw-source-kind-* words.
cw-source-keying-failed = تعذر بدء الإبراق بـCW: { $error } أوقف الإبراق وشغّله لتجرب من جديد.
cw-source-held = توقف { $source }: بقي مضغوطًا { $seconds } ثانية.
cw-source-kind-keys = مفتاح لوحة المفاتيح
cw-source-kind-mouse = زر الفأرة
cw-source-kind-midi = مفتاح MIDI
cw-source-kind-controller = مفتاح وحدة التحكم
cw-source-kind-serial = مفتاح تسلسلي
cw-keys-unknown = مفتاح مورس غير معروف: { $name }. استخدم اسمًا مثل KeyZ أو Space.
cw-keys-refused = رُفض مفتاح مورس: { $name }. هذا المفتاح مطلوب لشيء آخر.
cw-keys-shared = اختير مفتاح مورس مرتين: { $name }. يبرق أول ما يُذكر من النقطة والشرطة والمفتاح المستقيم.
cw-keys-terminal-unproven = لم تثبت مفاتيح الطرفية بعد. اضغط مفتاح مورس لتجربها.
cw-keys-terminal-all = تستطيع مفاتيح لوحة المفاتيح الإبراق في هذه الطرفية.
cw-keys-terminal-none = لا يمكن الإبراق بالمفاتيح هنا: هذه الطرفية لا ترسل تحرير المفاتيح الفعلي. استخدم أزرار الفأرة أو مفتاح MIDI.
cw-keys-terminal-control = لا يمكن الإبراق بمفتاحي Control في الطرفية. اختر مفتاحي القوسين في الإعدادات.
# The words of the settings row "Keying now", joined by a comma and a space.
cw-source-now-off = متوقف
cw-source-now-none = لا مفتاح
cw-keys-now-control-brackets = Control، القوسان
cw-keys-now-control = Control
cw-keys-now-brackets = القوسان
cw-keys-now-custom = مفاتيح خاصة
# $keys is one of the cw-keys-now-* words.
cw-keys-now-unproven = { $keys } لم تثبت
cw-mouse-now = الفأرة
# Mouse keying is set, but this app does not yet hand mouse buttons to keying.
cw-mouse-now-not-routed = الفأرة لا تبرق هنا بعد
cw-mouse-not-routed = لا تستطيع الفأرة الإبراق في هذا التطبيق بعد. أبرق بلوحة المفاتيح أو بمفتاح MIDI.
cw-mouse-on = الإبراق بالفأرة يعمل. الزر الأيسر نقطة، والأيمن شرطة، والأوسط مفتاح مستقيم.
cw-mouse-on-swapped = الإبراق بالفأرة يعمل. الزر الأيمن نقطة، والأيسر شرطة، والأوسط مفتاح مستقيم.
cw-mouse-set = الإبراق بالفأرة مضبوط. يبدأ مع الإبراق بـCW.
cw-mouse-off = الإبراق بالفأرة متوقف. تعمل الفأرة كالمعتاد.
# Said in the terminal reader each time it captures the mouse for keying.
cw-mouse-terminal-captured = النقرات والعجلة تذهب إلى الإبراق الآن. ونقرات قارئ الشاشة تبرق أيضًا، ولا تتحرك العجلة للتمرير.
cw-mouse-terminal-failed = يفشل الإبراق بالفأرة في هذه الطرفية: { $error } أبرق بمفتاح MIDI أو بمفتاحي القوسين.
## Beta 7: the keyer, said when keying turns on. $keyer is a keyer's name,
## as the settings list shows it.
cw-keyer-status = المُبرِق: { $keyer }، { $wpm } كلمة في الدقيقة.
cw-keyer-status-straight = المُبرِق: مفتاح مستقيم.
cw-decoder-spaces-off = المسافات التلقائية متوقفة.

## Beta 7, wave 4: the commands CW keying slower and faster. $wpm is the
## keying speed in words per minute.
cw-keying-speed = سرعة الإبراق { $wpm }.

cw-keying-speed-slowest = سرعة الإبراق { $wpm }، وهي الأبطأ.

cw-keying-speed-fastest = سرعة الإبراق { $wpm }، وهي الأسرع.

# Said at the first paddle press after the speed moved to the straight key's.
cw-keying-speed-from-hand = سرعة الإبراق { $wpm }، من يدك.

## Said after a keying setting changes. $units is a number of dits.
cw-keying-same-from-hand = يحدد المفتاح المستقيم حينئذ سرعة المجدافين.

cw-word-gap-in-effect = فاصل الكلمات الساري: { $units }.

# A value cut to half a dit at the keying speed.
cw-in-effect-ms = الساري: { $ms } ميلي ثانية.

# Asked before Delete clears the settings saved for each key.
cw-profiles-forget-question = نسيان الإعدادات المحفوظة لكل مفتاح؟ y أو n
## Beta 7: where keyed Morse code is typed, and the codes for editing.
## $key and $palette are key names, $char a character, $name and $other
## cw-code-name-* words, $pair a pair of Shift signs.
cw-typing-nowhere = لا شيء هنا يقبل النص المُبرَق.
cw-typing-nowhere-hint = شغّل وضع التحرير بـ{ $key }. أو افتح لوحة الأوامر بـ{ $palette }.
cw-typing-secret = لم يُقبل النص المُبرَق: حقل سري. اكتبه بلوحة المفاتيح.
## $text is what was keyed and not typed, said at the end of the word.
cw-typing-not-typed = { $text } لم يُكتب.
cw-typing-code-unused = شفرة { $name } غير مستخدمة هنا.
cw-typing-document-only = يكتب الإبراق في المستند فقط. الإعداد هو أين يكتب الإبراق بـCW.
cw-typing-enter-keyboard = يحتاج Enter إلى لوحة المفاتيح هنا.
cw-typing-close-first = أغلق هذا أولًا، ثم افتح اللوحة.
cw-typing-yes-keyboard = تحتاج الموافقة إلى لوحة المفاتيح هنا. أبرق N للرفض.
cw-typing-text-only = شفرتا Enter وEscape متوقفتان هنا. أرح المفتاح، أو اضغط Enter.
# Not said: it ends the keyed line while Shift waits.
cw-code-shift-mark = <shift>
cw-code-no-pair = لا إشارة Shift لـ{ $char }
cw-code-taken = لم تُستخدم شفرة { $name }: هي حرف من مورس.
cw-code-twice = لم تُستخدم شفرة { $name }: لـ{ $other } الشفرة نفسها.
cw-code-bad-pair = لم يُستخدم زوج Shift { $pair }: الزوج هو الإشارة المُبرَقة ثم الإشارة المكتوبة.
cw-code-name-shift = Shift
cw-code-name-backspace = Backspace
cw-code-name-enter = Enter
cw-code-name-space = المسافة
cw-code-name-escape = Escape
cw-code-name-palette = لوحة الأوامر
## Beta 7: practice by sending, call signs, document words, and the record
## of misses. $text is a group, $n and $groups numbers, $sent, $typed and
## $keyed characters, $chars a list of characters, $file a file name.
cw-practice-mode-send = التمرين بالإرسال: أبرق ما يظهر.
cw-practice-mode-copy = التمرين بالنسخ: اكتب ما تسمع.
cw-practice-sending = الإرسال.
cw-practice-keying-on = الإبراق بـCW يعمل في هذه الجولة.
cw-practice-send = أرسل: { $text }. المجموعة { $n } من { $groups }.
cw-practice-send-again = مرة أخرى. أرسل: { $text }. المجموعة { $n } من { $groups }.
cw-practice-send-score = { $correct } من { $total }. الأخطاء: { $missed }. أبرقتَ: { $keyed }.
cw-practice-send-wrong = { $sent } أُبرق { $typed }
cw-practice-send-missing = { $sent } لم يُبرق
cw-practice-send-waiting = لم يُبرق شيء بعد. أبرق المجموعة، أو اضغط Escape للإيقاف.
cw-practice-keying-lost = توقف التمرين: توقف الإبراق بـCW.
cw-practice-no-keying = تعذر بدء تمرين الإرسال: لم يعمل الإبراق بـCW. ابدأ من جديد حين يكون المفتاح جاهزًا.
cw-practice-callsigns-start =
    { $groups ->
        [one] إشارات النداء، مجموعة واحدة.
        [two] إشارات النداء، مجموعتان.
        [few] إشارات النداء، { $groups } مجموعات.
        [many] إشارات النداء، { $groups } مجموعة.
       *[other] إشارات النداء، { $groups } مجموعة.
    }
cw-practice-document-start =
    { $groups ->
        [one] كلمات المستند، مجموعة واحدة.
        [two] كلمات المستند، مجموعتان.
        [few] كلمات المستند، { $groups } مجموعات.
        [many] كلمات المستند، { $groups } مجموعة.
       *[other] كلمات المستند، { $groups } مجموعة.
    }
cw-practice-selection-start =
    { $groups ->
        [one] الكلمات المحددة، مجموعة واحدة.
        [two] الكلمات المحددة، مجموعتان.
        [few] الكلمات المحددة، { $groups } مجموعات.
        [many] الكلمات المحددة، { $groups } مجموعة.
       *[other] الكلمات المحددة، { $groups } مجموعة.
    }
cw-practice-no-document = لا مستند مفتوح. افتح مستندًا، ثم ابدأ هذا التمرين من جديد.
cw-practice-few-words = كلمات التمرين قليلة: { $count }، والمطلوب { $needed }. لا تُحسب إلا الكلمات من حروف وأرقام عادية.
cw-practice-set-aside = تضرر تقدم التمرين. سيبدأ من جديد، ويبقى الملف القديم باسم { $file }.
cw-practice-read-failed = تعذرت قراءة تقدم التمرين: { $error } لن يُحفظ تمرين هذه الجلسة.
cw-practice-save-failed = تعذر حفظ تقدم التمرين: { $error } أكمل جولة أخرى لتجرب من جديد.
cw-practice-prompt-closed = توقف التمرين: أُغلق طلب الإدخال.
cw-practice-idle = توقف التمرين: لم يُبرق شيء منذ { $minutes } دقيقة.
cw-char-colon = نقطتان رأسيتان
cw-char-apostrophe = فاصلة عليا
cw-char-hyphen = واصلة
cw-char-open-bracket = فتح قوس
cw-char-close-bracket = إغلاق قوس
cw-char-quote = علامة تنصيص
cw-char-plus = زائد
cw-char-at = علامة آت
cw-char-exclamation = علامة تعجب
cw-char-ampersand = علامة و
cw-char-semicolon = فاصلة منقوطة
cw-char-underscore = شرطة سفلية
cw-char-dollar = علامة دولار
cw-char-prosign = إشارة إجرائية
## Beta 7: the Morse code tree. $count and $lesson are numbers, $name a
## character's or place's name, $code a code in words (dah dit dah), $char
## a typed character, $a and $b two names.
cw-tree-title = شجرة شفرة مورس
cw-tree-open = شجرة شفرة مورس، { $count } شفرة.
cw-tree-open-lesson = شجرة شفرة مورس، الدرس { $lesson }: المعروض { $count }.
cw-tree-keys-1 = مفتاحا القوسين: نقطة وشرطة. اليسار: رجوع.
cw-tree-keys-2 = Home: البداية. أي حرف: ابحث عنه.

cw-tree-keys-zoom = Page Up وDown: تكبير. End: تغيير العرض.

cw-tree-keys-paddle = أثناء الإبراق: Page Up وDown للتكبير.

cw-tree-size-whole = الشجرة كلها في العرض.

cw-tree-size-whole-scrolls = الشجرة كلها بأصغر حجم. تُمرَّر.

cw-tree-size-follow = تتبع موضعي. التكبير { $percent } بالمئة.

cw-tree-size-follow-largest = تتبع موضعي. { $percent } بالمئة، الأكبر.

cw-tree-size-follow-smallest = تتبع موضعي. { $percent } بالمئة، الأصغر.

cw-tree-size-zoom = التكبير { $percent } بالمئة.

cw-tree-size-largest = التكبير { $percent } بالمئة، الأكبر.

cw-tree-size-smallest = التكبير { $percent } بالمئة، الأصغر.

cw-tree-button-zoom-in = تكبير

cw-tree-button-zoom-out = تصغير

cw-tree-button-whole = الشجرة كلها

cw-tree-button-follow = تتبع موضعي
cw-tree-dit = نقطة
cw-tree-dah = شرطة
cw-tree-row-keying-off = الإبراق: متوقف
cw-tree-row-keying-on = الإبراق: يعمل
cw-tree-find-later = { $name } ليس في هذا الدرس.
cw-tree-practice-running = أوقف التمرين أولًا بـEscape.
cw-tree-name-not-code = ليس شفرة
cw-tree-node = { $name }. { $code }.
cw-tree-empty = فارغ. { $code }.
cw-tree-later = ليس في هذا الدرس. { $code }.
cw-tree-start = البداية. لا شفرة بعد.
cw-tree-start-last = البداية. آخر ما أُبرق: { $name }.
cw-tree-row-dit = نقطة: { $name }
cw-tree-row-dah = شرطة: { $name }
cw-tree-row-back = رجوع: { $name }
cw-tree-row-no-dit = نقطة: لا فرع
cw-tree-row-no-dah = شرطة: لا فرع
cw-tree-row-no-back = رجوع: لا شيء، هذه البداية
cw-tree-row-all = العرض: كل الشفرات، { $count }
cw-tree-row-lesson = العرض: الدرس { $lesson }، { $count } حرفًا
cw-tree-name-empty = فارغ
cw-tree-name-start = البداية
cw-tree-name-later = ليس في هذا الدرس
cw-tree-name-exclamation = تعجب
cw-tree-name-dollar = دولار
cw-tree-or = { $a } أو { $b }
cw-tree-no-dit = لا نقطة من هنا.
cw-tree-no-dah = لا شرطة من هنا.
cw-tree-at-start = أنت في البداية بالفعل.
cw-tree-no-code = لا شفرة مورس لـ{ $char }.
cw-tree-not-code = ليس شفرة. { $code }.
cw-tree-not-code-long = ليس شفرة. { $count } عنصرًا.
cw-tree-all = عُرضت كل الشفرات، { $count }.
cw-tree-lesson = الدرس { $lesson } من { $total }: عُرض { $count } حرفًا.
cw-tree-no-sound = لا نغمة للشجرة. كلمات فقط.
cw-tree-legend = الخط المنقط: نقطة. الخط المتصل: شرطة.
cw-tree-drawing = شجرة شفرة مورس، رسم
cw-tree-branch-dit = فرع النقطة من { $name }.
cw-tree-branch-dah = فرع الشرطة من { $name }.
## Beta 7: "Set up a Morse key" and "Choose a Morse key input". Each row
## leads with what Enter does, and the device name comes last. $name is a
## MIDI input's name, or "NAME, k of n" for inputs of one name; $what is
## dit, dah, straight key or "note N".
cw-setup-row-press = اضغط مفتاح مورس الآن
cw-setup-row-wait = انتظر: قراءة مداخل MIDI
cw-setup-row-again = Enter: استمع من جديد
cw-setup-row-uses = Enter يستخدم: { $name }
cw-setup-row-uses-heard = Enter يستخدم، سُمعت { $what }: { $name }
cw-setup-row-learns = Enter يتعلم { $what }: { $name }
cw-setup-row-opening = جارٍ الفتح، انتظر: { $name }
cw-setup-row-tries = Enter يجرب: { $name }
cw-setup-row-tries-again = Enter يجرب من جديد: { $name }
cw-setup-row-will-not = لا يُفتح: { $name }
cw-setup-row-not-connected = غير متصل: { $name }
cw-setup-row-chosen = اختير. { $row }
cw-setup-row-midi-none = لا مداخل MIDI متصلة
cw-setup-row-midi-unavailable = مداخل MIDI: غير متاحة هنا
cw-setup-row-midi-failed = تعذر سرد مداخل MIDI
cw-setup-row-keys = المفاتيح: { $keys }. Enter يشرح
cw-setup-row-keys-unavailable = مفاتيح لوحة المفاتيح: غير متاحة هنا
cw-setup-row-keys-learn = Enter يتعلم المفاتيح، سُمع { $key }
cw-setup-row-keys-already = مفتاح مورس بالفعل: { $key }
cw-setup-row-mouse-use = Enter يستخدم أزرار الفأرة
cw-setup-row-mouse-on = أزرار الفأرة تبرق بالفعل
cw-setup-row-mouse-unavailable = أزرار الفأرة: غير متاحة هنا
cw-setup-row-automatic = Enter: مدخل MIDI تلقائي
cw-setup-row-list = Enter: اختر من قائمة بدلًا من ذلك
cw-setup-row-close = Enter: أغلق هذه القائمة

# Beta 7, wave 4: shown after a key is saved; Left and Right change it.
cw-setup-row-speed = سرعة الإبراق: { $wpm } كلمة في الدقيقة

cw-setup-speed-how = السهمان الأيسر والأيمن يغيّران سرعة الإبراق. أغلق ثم أبرق لتجربتها.
cw-setup-learn-title = النقطة والشرطة
cw-setup-learn-dit-wait = النقطة: اضغط ذلك الجانب الآن
cw-setup-learn-dit = النقطة: { $what }
cw-setup-learn-dah-first = الشرطة: اضغط جانب النقطة أولًا
cw-setup-learn-dah-wait = الشرطة: اضغطها. مفتاح مستقيم: Enter
cw-setup-learn-dah = الشرطة: { $what }
cw-setup-learn-save-none = حفظ: لم يُسمع شيء بعد
cw-setup-learn-save-straight = Enter: احفظ كمفتاح مستقيم
cw-setup-learn-save-both = Enter: احفظ النقطة والشرطة
# The learn step for a MIDI input: the input is saved too.
cw-setup-learn-save-straight-input = Enter: احفظ المفتاح المستقيم والمدخل: { $name }
cw-setup-learn-save-both-input = Enter: احفظ النقطة والشرطة والمدخل: { $name }
cw-setup-learn-again = Enter: ابدأ من جديد
cw-setup-learn-back = Enter: ارجع إلى المداخل
cw-setup-choose-find = Enter: اعثر على مفتاحي بالضغط عليه
cw-setup-choose-off = Enter: لا مدخل MIDI
cw-setup-choose-input = Enter يختار: { $name }
cw-setup-choose-chosen = اختير: { $what }
cw-setup-choose-chosen-absent = اختير، غير متصل: { $name }
cw-setup-choose-reading = قراءة مداخل MIDI
cw-setup-choose-late = مداخل MIDI: لا رد بعد
cw-setup-choose-keys = المفاتيح: { $keys }. Enter يغيّر
cw-setup-choose-mouse-on = أزرار الفأرة: تعمل. Enter يوقف
cw-setup-choose-mouse-off = أزرار الفأرة: متوقفة. Enter يشغّل
## The chooser's "Chosen:" words for the two rows that name no input.
cw-setup-what-automatic = مدخل MIDI تلقائي
cw-setup-what-off = لا مدخل MIDI
## $ways is the ways offered here, joined with commas.
cw-setup-intro = إعداد مفتاح مورس. اضغطه الآن: { $ways }. يُسمّى كل ضغط مع صفه. Enter يعمل على الصف المحدد. Escape يغادر.
cw-setup-way-midi = مفتاح MIDI
cw-setup-way-keys = مفتاح لوحة مفاتيح
cw-setup-way-mouse = زر فأرة
cw-setup-intro-none = إعداد مفتاح مورس. لا يُسمع أي مفتاح هنا. تنقل بالأسهم إلى صف. Enter يعمل عليه. Escape يغادر.
cw-setup-paused = الإبراق بـCW متوقف مؤقتًا ما دام الإعداد مفتوحًا.
cw-setup-choose-intro = اختيار مدخل مفتاح مورس. Enter يعمل على صف. لا شيء يُفتح هنا.
cw-setup-learn-intro-midi = النقطة والشرطة. اضغط جانب النقطة، ثم جانب الشرطة. جانب واحد فقط: Enter. المدخل: { $name }.
cw-setup-learn-intro-keys = مفتاحا النقطة والشرطة. اضغط مفتاح النقطة، ثم مفتاح الشرطة. مفتاح واحد فقط: Enter.
cw-setup-how = اضغط مفتاح مورس. الأسهم تتنقل. Enter يعمل على الصف المحدد. Escape يغادر.
cw-setup-learn-how = اضغط جانب النقطة، ثم جانب الشرطة. ثم Enter على صف الحفظ.
cw-setup-prompt-first = أغلق طلب الإدخال أولًا.
cw-setup-closed = أُغلق الإعداد.
cw-setup-choose-closed = أُغلقت قائمة المداخل.
cw-setup-nothing-changed = لم يتغير شيء.
cw-setup-keying-on-again = الإبراق بـCW يعمل من جديد.
cw-setup-keying-off = الإبراق بـCW متوقف. { $key } يشغّله.
cw-setup-keying-off-no-key = الإبراق بـCW متوقف. أمر الإبراق بـCW يشغّله.
cw-setup-keying-lost = كان الإبراق بـCW يعمل وتعذرت إعادة تشغيله. هو متوقف.
cw-setup-ready = جاهز. اضغط مفتاح مورس الآن.
cw-setup-not-opened-one = لم يُفتح مدخل واحد. Enter على صفه يجربه: { $name }.
cw-setup-not-opened-many = لم تُفتح بعد { $count } من المداخل. Enter على صف منها يجربه.
# $count is a number of seconds.
cw-setup-no-list = لا قائمة بمداخل MIDI خلال { $count } ثانية. تعمل الصفوف الأخرى.
cw-setup-connected = اتصل، الصف { $row } من { $count }: { $name }.
cw-setup-disconnected = انقطع الاتصال: { $name }.
cw-setup-no-answer = لا رد، ولا استماع. Enter على صفه يجرب من جديد: { $name }.
cw-setup-trying = جارٍ الفتح، حتى { $seconds } ثانية: { $name }.
cw-setup-still-opening = ما زال يُفتح: { $name }.
cw-setup-try-listening = الاستماع جارٍ الآن. اضغط مفتاحك: { $name }.
cw-setup-try-no-answer = لا رد خلال { $seconds } ثانية. هل هو يعمل؟ { $name }.
cw-setup-try-busy = ما زال مدخل آخر يُفتح. انتظر، أو اضغط Escape.
cw-setup-will-not-open = لا يُفتح. افصله ثم صِله من جديد: { $name }.
cw-setup-not-connected = غير متصل. صِله فيظهر هنا: { $name }.
cw-setup-gone = لم يعد متصلًا. لم يُحفظ شيء: { $name }.
cw-setup-silence = لم يُسمع شيء خلال { $seconds } ثانية. توقف الاستماع. Enter يستمع من جديد.
cw-setup-listen-failed = فشل الاستماع إلى MIDI. تعمل الصفوف الأخرى.
cw-setup-heard-midi = سُمعت { $what }، الصف { $row } من { $count }: { $name }.
cw-setup-heard-key = سُمع المفتاح { $key }، الصف { $row } من { $count }.
# $button is left mouse, right mouse or middle mouse.
cw-setup-heard-mouse = سُمع { $button }، الصف { $row } من { $count }.
cw-setup-button-left = الزر الأيسر للفأرة
cw-setup-button-right = الزر الأيمن للفأرة
cw-setup-button-middle = الزر الأوسط للفأرة
cw-setup-enter-uses = Enter يستخدمه.
cw-setup-enter-learns = Enter يتعلمه.
cw-setup-what-dit = نقطة
cw-setup-what-dah = شرطة
cw-setup-what-straight = مفتاح مستقيم
cw-setup-what-note = النوتة { $note }
cw-setup-keys-cannot = لا يمكن الإبراق بمفاتيح لوحة المفاتيح هنا. استخدم صفًا آخر.
# A letter while setup has stopped listening.
cw-setup-not-listening = لا استماع الآن. Enter على الصف 1 يستمع من جديد.
# Two inputs share a name and textweaver cannot tell them apart.
cw-setup-twins = مدخلان يحملان هذا الاسم. لم يُفتح: { $name }.
cw-setup-keys-how = اضغط المفتاح الذي تريده مفتاح مورس. ثم Enter على هذا الصف.
cw-setup-keys-set = ضُبطت المفاتيح: { $keys }. لا شيء يتغير.
cw-setup-mouse-set = أزرار الفأرة تبرق بالفعل. لا شيء يتغير.
cw-setup-already-chosen = اختير بالفعل. لا شيء يتغير.
cw-setup-learn-dit-heard = النقطة: { $what }. اضغط الآن جانب الشرطة.
cw-setup-learn-dah-heard = الشرطة: { $what }. Enter يحفظ الاثنين.
cw-setup-learn-same = مثل النقطة: { $what }. اضغط الجانب الآخر.
cw-setup-learn-other-midi = تُجوهل: ليس من هذا المدخل.
cw-setup-learn-other-keys = تُجوهل: ليس مفتاح لوحة مفاتيح.
cw-setup-custom-kept = تبقى المفاتيح الخاصة محفوظة.
cw-setup-saved-midi = حُفظ: مدخل مفتاح مورس { $name }.
cw-setup-saved-notes = حُفظ: نوتة النقطة { $dit }، والشرطة { $dah }، والمدخل { $name }.
cw-setup-saved-straight-note = حُفظ: نوتة المفتاح المستقيم { $note }، والمدخل { $name }.
cw-setup-saved-keys = حُفظت المفاتيح. النقطة { $dit }، والشرطة { $dah }.
cw-setup-saved-straight-key = حُفظ: المفتاح المستقيم { $key }.
cw-setup-saved-mouse = حُفظ: الإبراق بالفأرة يعمل. الزر الأيسر نقطة، والأيمن شرطة، والأوسط مستقيم.
cw-setup-saved-mouse-swapped = حُفظ: الإبراق بالفأرة يعمل. الزر الأيمن نقطة، والأيسر شرطة، والأوسط مستقيم.
cw-setup-saved-automatic = حُفظ: مدخل MIDI تلقائي. يُستخدم محوّل مفتاح معروف حين يتصل.
# Said after a save failed part way, when every setting was put back.
cw-setup-saved-none = لم يُحفظ شيء. الإعدادات كما كانت.
# Said after a save failed part way, when some could not be put back.
# $settings names each such setting, joined by a comma and a space.
cw-setup-saved-stayed = لم يُعَد كل شيء. ما زال متغيرًا: { $settings }.

# Practice by listening and by echo (beta 7).
cw-practice-mode-listen = التمرين بالاستماع: اسمع المجموعة ثم الإجابة.
cw-practice-mode-echo = التمرين بالصدى: اسمع المجموعة ثم أبرقها.
cw-practice-listen-start = الاستماع. لكل مجموعة وقفة ثم الإجابة.
cw-practice-listen-again = مرة أخرى. الاستماع، المجموعة { $n } من { $groups }.
# $answer is the group, its characters named and spaced.
cw-practice-listen-answer = الإجابة: { $answer }.
# A long answer, cut to fit one line.
cw-practice-listen-more = الإجابة: { $answer } وأكثر.
cw-practice-listen-hint = الاستماع. Enter يعيد. Escape يوقف.
cw-practice-listen-done =
    { $groups ->
        [one] انتهت جولة الاستماع: مجموعة واحدة.
        [two] انتهت جولة الاستماع: مجموعتان.
        [few] انتهت جولة الاستماع: { $groups } مجموعات.
        [many] انتهت جولة الاستماع: { $groups } مجموعة.
       *[other] انتهت جولة الاستماع: { $groups } مجموعة.
    }
cw-practice-listen-refused = الاستماع يحتاج إلى صوت ناطق. CW هو محرك الكلام.
cw-practice-echo = تمرين الصدى.
cw-practice-echo-keying-on = تمرين الصدى: الإبراق بـCW يعمل في هذه الجولة.
cw-practice-echo-group = أبرق ما سمعته. المجموعة { $n } من { $groups }.
cw-practice-echo-again = مرة أخرى. أبرقها. المجموعة { $n } من { $groups }.
cw-practice-echo-refused = الصدى يحتاج إلى صوت ناطق. CW هو محرك الكلام.
# The character order, said when a round starts and as a progress row.
cw-practice-order-cwa = الترتيب: CW Academy.
cw-practice-order-custom = الترتيب: ترتيبك الخاص.
cw-practice-order-dropped =
    { $count ->
        [one] الترتيب الخاص: أُهمل حرف واحد.
        [two] الترتيب الخاص: أُهمل حرفان.
        [few] الترتيب الخاص: أُهملت { $count } أحرف.
        [many] الترتيب الخاص: أُهمل { $count } حرفًا.
       *[other] الترتيب الخاص: أُهمل { $count } حرفًا.
    }
cw-practice-order-fallback = الترتيب الخاص قصير جدًا. يُستخدم ترتيب Learn CW Online.
# $names: the prosigns left out, as written (<SK>), joined by a comma.
cw-practice-order-prosigns =
    { $count ->
        [one] الترتيب الخاص: أُهملت { $names }. لا يمكن الحكم عليها بعد.
        [two] الترتيب الخاص: أُهملت { $names }. لا يمكن الحكم عليهما بعد.
        [few] الترتيب الخاص: أُهملت { $names }. لا يمكن الحكم عليها بعد.
        [many] الترتيب الخاص: أُهملت { $names }. لا يمكن الحكم عليها بعد.
       *[other] الترتيب الخاص: أُهملت { $names }. لا يمكن الحكم عليها بعد.
    }
# Choose the Koch lesson.
cw-practice-lesson-ask = درس كوخ، من 1 إلى { $total }:
cw-practice-lesson-set =
    { $count ->
        [one] درس كوخ { $lesson } من { $total }: حرف واحد، الجديد: { $new }.
        [two] درس كوخ { $lesson } من { $total }: حرفان، الجديد: { $new }.
        [few] درس كوخ { $lesson } من { $total }: { $count } أحرف، الجديد: { $new }.
        [many] درس كوخ { $lesson } من { $total }: { $count } حرفًا، الجديد: { $new }.
       *[other] درس كوخ { $lesson } من { $total }: { $count } حرفًا، الجديد: { $new }.
    }
cw-practice-lesson-invalid = ليس درسًا: اكتب رقمًا من 1 إلى { $total }.
# The session reminder.
cw-practice-reminder =
    { $minutes ->
        [one] دقيقة واحدة من التمرين. وقت مناسب للتوقف.
        [two] دقيقتان من التمرين. وقت مناسب للتوقف.
        [few] { $minutes } دقائق من التمرين. وقت مناسب للتوقف.
        [many] { $minutes } دقيقة من التمرين. وقت مناسب للتوقف.
       *[other] { $minutes } دقيقة من التمرين. وقت مناسب للتوقف.
    }
# Practice progress, one row each.
cw-progress-none = لا تمرين بعد. جرب تمرين كوخ.
cw-progress-lesson = الدرس: { $lesson } من { $total }.
# The newest character of the lesson, on a row of its own.
cw-progress-newest = الجديد: { $new }.
cw-progress-mode-copy = الوضع: النسخ.
cw-progress-mode-send = الوضع: الإرسال.
cw-progress-mode-listen = الوضع: الاستماع.
cw-progress-mode-echo = الوضع: الصدى.
# $scores: up to three percentages, newest last, joined by a comma.
cw-progress-copy = النسخ: { $scores } بالمئة.
cw-progress-send = الإرسال: { $scores } بالمئة.
cw-progress-missed-copy = أخطاء النسخ: { $chars }.
cw-progress-missed-send = أخطاء الإرسال: { $chars }.
cw-progress-confused-copy =
    { $count ->
        [one] خلط: { $sent } كُتب { $answered }، مرة واحدة، في النسخ.
        [two] خلط: { $sent } كُتب { $answered }، مرتان، في النسخ.
        [few] خلط: { $sent } كُتب { $answered }، { $count } مرات، في النسخ.
        [many] خلط: { $sent } كُتب { $answered }، { $count } مرة، في النسخ.
       *[other] خلط: { $sent } كُتب { $answered }، { $count } مرة، في النسخ.
    }
cw-progress-confused-send =
    { $count ->
        [one] خلط: { $sent } أُبرق { $answered }، مرة واحدة، في الإرسال.
        [two] خلط: { $sent } أُبرق { $answered }، مرتان، في الإرسال.
        [few] خلط: { $sent } أُبرق { $answered }، { $count } مرات، في الإرسال.
        [many] خلط: { $sent } أُبرق { $answered }، { $count } مرة، في الإرسال.
       *[other] خلط: { $sent } أُبرق { $answered }، { $count } مرة، في الإرسال.
    }
# The same, without the count, when the row would pass 40 characters.
cw-progress-confused-copy-short = خلط: { $sent } كُتب { $answered }، في النسخ.
cw-progress-confused-send-short = خلط: { $sent } أُبرق { $answered }، في الإرسال.
cw-progress-today =
    { $minutes ->
        [one] اليوم: دقيقة واحدة.
        [two] اليوم: دقيقتان.
        [few] اليوم: { $minutes } دقائق.
        [many] اليوم: { $minutes } دقيقة.
       *[other] اليوم: { $minutes } دقيقة.
    }
# Said once a run, when the code tree first opens.
cw-tree-map = خريطة للاستكشاف. تعلّم بالسمع مع التمارين.

## The Morse key comfort check (beta 7). $step is one of the step
## messages below; $what is one of the cw-comfort-what names.
cw-comfort-open = فحص الراحة. { $step } يخرج Escape دون تغيير شيء.

cw-comfort-step-dits = أرسل نقطة واحدة عشر مرات. توقف قليلًا بين كل مرة.

cw-comfort-step-dahs = أرسل شرطة واحدة عشر مرات. توقف قليلًا بين كل مرة.

cw-comfort-step-short = اضغط عشر ضغطات قصيرة. توقف قليلًا بين كل ضغطة.

cw-comfort-step-long = اضغط عشر ضغطات طويلة، بوصفها شرطات. توقف قليلًا بين كل ضغطة.

cw-comfort-row-dits = الخطوة 1 من 2: عشر نقاط

cw-comfort-row-dahs = الخطوة 2 من 2: عشر شرطات

cw-comfort-row-short = الخطوة 1 من 2: عشر ضغطات قصيرة

cw-comfort-row-long = الخطوة 2 من 2: عشر ضغطات طويلة

cw-comfort-row-count = الضغطات حتى الآن: { $count }

cw-comfort-row-next = Enter: الخطوة التالية الآن

cw-comfort-row-finish = Enter: إنهاء وقراءة النتائج

cw-comfort-row-leave = Enter: خروج دون تغيير شيء

# Said once a step, at five presses.
cw-comfort-count =
    { $count ->
        [one] ضغطة واحدة.
        [two] ضغطتان.
        [few] { $count } ضغطات.
        [many] { $count } ضغطة.
       *[other] { $count } ضغطة.
    }

cw-comfort-keying-failed = لم يبدأ الإبراق. لا فحص للراحة.

cw-comfort-keying-off = توقف الإبراق. أُغلق فحص الراحة.

cw-comfort-left = غادرت فحص الراحة. لم يتغير شيء.

cw-comfort-closed = أُغلق فحص الراحة.

cw-comfort-closed-nothing = أُغلق فحص الراحة. لم يتغير شيء.

cw-comfort-done =
    { $count ->
        [0] النتائج جاهزة. لا تغيير مقترحًا.
        [one] النتائج جاهزة. اقتراح واحد.
        [two] النتائج جاهزة. اقتراحان.
        [few] النتائج جاهزة. { $count } اقتراحات.
        [many] النتائج جاهزة. { $count } اقتراحًا.
       *[other] النتائج جاهزة. { $count } اقتراح.
    }

cw-comfort-what-dits = النقاط

cw-comfort-what-dahs = الشرطات

cw-comfort-what-short = الضغطات القصيرة

cw-comfort-what-long = الضغطات الطويلة

cw-comfort-too-few = { $what }: ما يكفي للقياس غير متوفر.

cw-comfort-uneven = { $what }: غير منتظمة لتُقرأ.

cw-comfort-times = { $what }: { $typical } ميلي ثانية في المعتاد. الأقصر { $shortest }.

cw-comfort-instant = { $what }: فورية. يرسل المفتاح الضغط والرفع معًا.

cw-comfort-paddles-only = يعمل كمجدافين لا كمفتاح مستقيم.

cw-comfort-no-key = لم يُعدّ أي مفتاح مورس. استخدم أولًا إعداد مفتاح مورس.

cw-comfort-one-each = { $what }: عنصر واحد لكل ضغطة. جيد.

cw-comfort-overran = { $what }: { $n } من { $count } ضغطة أرسلت عنصرين أو أكثر.

cw-comfort-dit-length = طول النقطة: { $ms } ميلي ثانية. نحو { $wpm } كلمة في الدقيقة.

cw-comfort-dah-ratio = طول الشرطة: { $ratio } أضعاف النقطة.

cw-comfort-bounce = الارتداد: حتى { $ms } ميلي ثانية.

cw-comfort-no-bounce = الارتداد: لم يُرَ شيء.

cw-comfort-none-suggested = لا تغيير مقترحًا.

cw-comfort-offer-speed = الإبراق بسرعة { $value } كلمة في الدقيقة. الآن { $now }. يضبطها Enter.

cw-comfort-offer-pause = فترة التوقف قبل التكرار { $value } ميلي ثانية. الآن { $now }. يضبطها Enter.

cw-comfort-offer-dah = طول الشرطة { $value } نقطة. الآن { $now }. يضبطه Enter.

cw-comfort-offer-filter = مرشح التلامس { $value } ميلي ثانية. الآن { $now }. يضبطه Enter.

# A change in words, inside the rows below.
cw-comfort-change-speed = سرعة الإبراق { $value } كلمة في الدقيقة

cw-comfort-change-pause = فترة التوقف قبل التكرار { $value } ميلي ثانية

cw-comfort-change-dah = طول الشرطة { $value } نقطة

cw-comfort-change-filter = مرشح التلامس { $value } ميلي ثانية

cw-comfort-row-set = ضُبط: { $change }.

cw-comfort-already-set = مضبوط من قبل: { $change }.

cw-comfort-row-all =
    { $count ->
        [one] تطبيق الكل: تغيير واحد. { $changes }. يضبطه Enter.
        [two] تطبيق الكل: تغييران. { $changes }. يضبطهما Enter.
        [few] تطبيق الكل: { $count } تغييرات. { $changes }. يضبطها Enter.
        [many] تطبيق الكل: { $count } تغييرًا. { $changes }. يضبطها Enter.
       *[other] تطبيق الكل: { $count } تغيير. { $changes }. يضبطها Enter.
    }

cw-comfort-row-all-done = تطبيق الكل: لا شيء بقي للضبط

cw-comfort-row-close = Enter: إغلاق فحص الراحة

## "Press any key" in the key setup (beta 7). $key is a key's name in
## words: "Left Control", "Volume up", "F13".
cw-setup-any-row-dit = Enter: اضغط أي مفتاح للنقطة

cw-setup-any-row-dah = Enter: اضغط أي مفتاح للشرطة

cw-setup-any-row-listening = الاستماع إلى مفتاح. Escape يوقف

cw-setup-any-row-uses-dit = Enter يستخدم { $key } للنقطة

cw-setup-any-row-uses-dah = Enter يستخدم { $key } للشرطة

# $warning is one of the cw-setup-any-warn messages, kept on the row.
cw-setup-any-row-uses-dit-warn = Enter يستخدم { $key } للنقطة. { $warning }

cw-setup-any-row-uses-dah-warn = Enter يستخدم { $key } للشرطة. { $warning }

cw-setup-any-press-dit = اضغط مفتاح النقطة. Escape يوقف.

cw-setup-any-press-dah = اضغط مفتاح الشرطة. Escape يوقف.

cw-setup-any-heard = سُمع { $key }. Enter يستخدمه.

# $warning is one of the cw-setup-any-warn messages.
cw-setup-any-heard-warn = سُمع { $key }. { $warning } Enter يستخدمه.

cw-setup-any-warn-volume = وهو يغيّر الصوت أيضًا.

cw-setup-any-warn-media = وهو يتحكم أيضًا فيما يُشغَّل.

cw-setup-any-warn-print-screen = وقد يلتقط الشاشة أيضًا.

cw-setup-any-warn-control = وهو يوقف قارئ الشاشة عن الكلام أيضًا.

cw-setup-any-confirm = سُمع { $key }، وتستخدمه القوائم أيضًا. اضغطه مرة أخرى لاستخدامه، أو اضغط مفتاحًا آخر.

cw-setup-any-refused = لا يصلح { $key } مفتاح مورس. اضغط غيره، أو Escape.

cw-setup-any-unknown = لا اسم لذلك المفتاح، فلا يصلح للإبراق. اضغط غيره، أو Escape.

cw-setup-any-stopped = توقف الاستماع. لم يُختر مفتاح.

# After a Morse key is saved in the setup.
cw-setup-comfort-hint = جرّب بعد ذلك فحص راحة مفتاح مورس. يلائم الإبراق يدك، في أدوات، شفرة مورس.

# Tap keying (beta 8): keys that send press and release together.
cw-tap-dropped =
    { $count ->
        [one] طابور النقر ممتلئ. سقطت ضغطة.
        [two] طابور النقر ممتلئ. سقطت ضغطتان.
        [few] طابور النقر ممتلئ. سقطت { $count } ضغطات.
        [many] طابور النقر ممتلئ. سقطت { $count } ضغطة.
       *[other] طابور النقر ممتلئ. سقطت { $count } ضغطة.
    }
cw-tap-hold-suits = قد يناسب الضغط المستمر هذا المفتاح.
cw-tap-terminal-only = لا تُبرق هنا إلا مفاتيح النقر: هذه الطرفية لا ترسل تحرير المفاتيح. استخدم أزرار الفأرة أو مفتاح MIDI للبقية.
cw-setup-any-warn-arrows = أثناء الإبراق لا يتحرك. تبقى القوائم والنص في مكانها. { $key } يوقف الإبراق.
cw-setup-any-warn-pages = أثناء الإبراق لا يقلّب الصفحات. تبقى أزرار التكبير في شجرة الشفرة تكبّرها. { $key } يوقف الإبراق.
cw-setup-tap-ask = الإبراق بالنقر. هل يرسل هذا المفتاح الضغط والرفع معًا، كما تفعل كثير من مقلّبات الصفحات؟ الصفوف التالية تجيب.
cw-setup-tap-row-check = افحصه عني
cw-setup-tap-row-checking = جارٍ الفحص: ضغطة بعد ضغطة
cw-setup-tap-row-yes = نعم، استخدم الإبراق بالنقر: Enter يحفظ
cw-setup-tap-row-no = لا: Enter يحفظ مفاتيح ضغط مستمر
cw-setup-tap-check-press = اضغط المفتاح { $count } مرات. ضغطة بعد ضغطة.
cw-setup-tap-found-instant = فوري. شُغّل الإبراق بالنقر.
cw-setup-tap-found-holds = يقيس مدة الضغط. بقي الضغط المستمر.
cw-setup-tap-straight-refused = رُفض: المفتاح المستقيم لا ينقر.
cw-setup-saved-tap-keys = حُفظت مفاتيح النقر. النقطة { $dit }، والشرطة { $dah }.
cw-comfort-offer-tap-dit = شغّل الإبراق بالنقر لهذا المفتاح. مفتاح النقطة؛ يضبطه Enter.
cw-comfort-offer-tap-dah = شغّل الإبراق بالنقر لهذا المفتاح. مفتاح الشرطة؛ يضبطه Enter.
cw-comfort-change-tap-dit = الإبراق بالنقر لمفتاح النقطة
cw-comfort-change-tap-dah = الإبراق بالنقر لمفتاح الشرطة
