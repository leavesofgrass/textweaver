### Book catalogs (OPDS) and reading position sync (KOSync), beta 7.

## The settings section, and the Tools submenu.
section-catalogs = الكتالوجات

menu-catalogs = الكتالوجات

## Until each command is built, and in a version without catalogs.
catalogs-not-ready = كتالوجات الكتب لم تُبنَ بعد؛ ستأتي في إصدار لاحق.

position-sync-not-ready = مزامنة الموضع لم تُبنَ بعد؛ ستأتي في إصدار لاحق.

catalogs-not-in-build = كتالوجات الكتب غير موجودة في هذا الإصدار. استخدم حزمة إصدار منشور.

position-sync-not-in-build = مزامنة الموضع غير موجودة في هذا الإصدار. استخدم حزمة إصدار منشور.

## Why a request failed: the fixed sentences $reason is chosen from.
catalog-reason-no-network = لا يوجد اتصال بالشبكة.

catalog-reason-timeout = لم يصل رد في الوقت المناسب.

catalog-reason-name-not-found = لم يُعثر على اسم مضيفه.

catalog-reason-refused = رُفض الاتصال.

catalog-reason-closed = أُغلق الاتصال مبكرًا.

catalog-reason-server-fault = أبلغ الخادم عن خطأ من جهته.

catalog-reason-not-there = الصفحة غير موجودة.

catalog-reason-redirects = إعادة توجيه أكثر من اللازم.

catalog-reason-unreadable = تعذرت قراءة رده.

catalog-reason-too-large = تجاوز رده حد الحجم.

catalog-reason-stalled = توقف النقل.

catalog-reason-not-saved = تعذر حفظ الملف على هذا الحاسوب.

catalog-reason-certificate-expired = انتهت صلاحية الشهادة.

catalog-reason-certificate-unknown = الشهادة من جهة إصدار مجهولة.

catalog-reason-certificate-host = الشهادة تسمّي مضيفًا آخر.

catalog-reason-other = فشل الطلب لسبب آخر.

## The servers list: empty, it says what it is and what to do next, in
## two lines.
catalog-no-server = لا خادم محفوظ. أضف واحدًا في أدوات، الكتالوجات.

catalog-servers-empty-hint = أضف هنا خادمًا أو كتالوجًا معروفًا.

catalog-signed-in = سُجّل الدخول باسم { $user }.

catalog-server-unknown = لا خادم محفوظ باسم { $server }. راجع القائمة في أدوات، الكتالوجات.

catalog-switched = جرى التبديل إلى { $server }.

## The server form, its file, and forgetting.
catalog-saved = حُفظ { $server }.

catalog-save-untested = حفظ { $server } من دون اختبار ناجح؟ y أو n

catalog-test-passed = { $server } يرد: { $title }.

catalog-name-taken = { $server } محفوظ من قبل. اختر اسمًا آخر.

catalog-address-bad = ليس عنوان ويب. اكتب عنوانًا يبدأ بـhttps.

catalog-address-missing = لم يُكتب عنوان. اكتب عنوان كتالوج أو عنوان مزامنة أو الاثنين.

catalog-secret-address-kept = العنوان محفوظ سرًّا لـ{ $server }. هو في مخزن بيانات الاعتماد.

catalog-keep-password-ask = الإبقاء على كلمة المرور المحفوظة؟ y أو n. عنوان كتالوج { $server } صار الآن عند { $host }؛ لا تنسى كلمة المرور.

position-sync-keep-password-ask = استخدام كلمة المرور المحفوظة للمزامنة؟ y أو n. عنوان مزامنة { $server } صار الآن عند { $host }؛ لا تنسى كلمة مرور المزامنة المحفوظة.

position-sync-keep-catalog-ask = استخدام كلمة المرور المحفوظة للمزامنة؟ y أو n. عنوان مزامنة { $server } صار الآن عند { $host }؛ نعم ترسل إليه مفتاحًا مصنوعًا من كلمة مرور الكتالوج.

position-sync-keep-moved-catalog-ask = استخدام كلمة المرور المحفوظة للمزامنة؟ y أو n. انتقل عنوان مزامنة { $server } إلى { $host }؛ نعم ترسل إليه مفتاحًا مصنوعًا من كلمة مرور الكتالوج. لا تحجبها ولا تحذف شيئًا.

catalog-keep-moved-ask = الإبقاء على كلمة المرور المحفوظة؟ y أو n. انتقل عنوان كتالوج { $server } إلى { $host }؛ لا تحجب كلمة المرور ولا تحذف شيئًا.

position-sync-keep-moved-ask = استخدام كلمة المرور المحفوظة للمزامنة؟ y أو n. انتقل عنوان مزامنة { $server } إلى { $host }؛ لا تحجبها ولا تحذف شيئًا.

catalog-keep-held = حُجب الإرسال: لا شيء يذهب إلى { $host } من أجل { $server }. عدّل الخادم أو انسَ كلمة مروره المحفوظة للمتابعة.

position-sync-own-password = تطلب المزامنة كلمة مرور خاصة بها: كلمة مرور الكتالوج تبقى مع كتالوج { $server }.

position-sync-same-login-ask = إرسال كلمة مرور الكتالوج إلى المزامنة أيضًا؟ y أو n. مزامنة الموضع عند { $host } تتلقى مفتاحًا مصنوعًا منها.

catalog-secret-unreadable = لم يُحفظ: تعذرت قراءة العنوان المحفوظ لـ{ $server } من مخزن بيانات الاعتماد. افتح قفله أو اكتب العنوان من جديد.

catalog-store-unanswered = توقف: لم يرد مخزن بيانات الاعتماد بخصوص { $server }. لم يُرسل شيء؛ افتح قفله وجرّب من جديد.

position-sync-refused-catalog-kept = رفضت المزامنة كلمة المرور: { $server }. قبلها الكتالوج ويحتفظ بها. تطلب المزامنة الآن كلمة مرور خاصة بها.

catalog-saved-without-password = حُفظ { $server } من دون كلمة مروره: رفضها الخادم.

catalog-plain-http-ask = تسجيل الدخول من دون تشفير؟ y أو n. كلمة مرور { $server } تعبر الشبكة نصًّا عاديًّا.

catalog-plain-http-key-ask = إرسال المفتاح من دون تشفير؟ y أو n. المفتاح في عنوان { $server } يعبر الشبكة نصًّا عاديًّا.

position-sync-plain-http-ask = تسجيل الدخول إلى المزامنة من دون تشفير؟ y أو n. قد يكشف المفتاح المرسل كلمة المرور.

catalog-private-link-ask = اتباع رابط إلى شبكتك الخاصة؟ y أو n. { $host } عنوان خاص.

catalog-forget-ask = نسيان { $server }؟ y أو n. تبقى كتبه حيث هي.

catalog-forgotten = نُسي { $server }. تبقى كتبه في { $folder }.

catalog-password-forgotten = نُسيت كلمة المرور المحفوظة لـ{ $server }.

catalog-password-not-saved = لا كلمة مرور محفوظة لـ{ $server }.

catalog-signed-out = سُجّل الخروج من { $server }.

catalog-signed-out-saved-unused = سُجّل الخروج من { $server }. لن تُستخدم كلمة مروره المحفوظة مجددًا حتى يُغلق textweaver أو تكتبها من جديد.

catalog-password-not-removed = لم تُزل: احتفظ مخزن بيانات الاعتماد بكلمة مرور لـ{ $server }. افتح قفل المخزن ثم استخدم نسيان كلمة مرور محفوظة.

catalog-forgotten-secret-kept = لم يُزل كل شيء: احتفظ مخزن بيانات الاعتماد بسر من أسرار { $server }. أزله بمدير بيانات الاعتماد في النظام.

catalog-add-not-cleared = لم يُضف: تعذرت إزالة سر قديم باسم { $server }. افتح قفل مخزن بيانات الاعتماد واحفظ من جديد.

catalog-secret-session-only = محفوظ حتى يُغلق textweaver فقط: رفض مخزن بيانات الاعتماد سرًّا من أسرار { $server }. عدّل الخادم واحفظ من جديد للإبقاء عليه.

prompt-catalog-password = كلمة مرور { $server }، Enter يلغي

prompt-catalog-sync-password = كلمة مرور المزامنة، { $server }، Enter يلغي

catalog-password-empty = لم تُكتب كلمة مرور، فلا شيء يُرسل. إن أرادها الخادم فقد تكفي أي كلمة.

catalog-password-no-store = لا مخزن لبيانات الاعتماد هنا: كلمة مرور { $server } محفوظة حتى يُغلق textweaver فقط.

catalog-exported = حُفظ ملف الخادم: { $file }. يحوي { $server } من دون كلمة مروره.

catalog-exported-without-key = حُذف العنوان من الملف: يحوي مفتاحًا. اكتبه من جديد بعد إضافة الملف.

catalog-imported = أُضيف { $server } من الملف. اكتب كلمة مروره لتسجيل الدخول.

catalog-import-bad = ليس ملف خادم: { $file }. اختر ملفًا صُنع بـحفظ خادم في ملف.

catalog-import-secret-refused = حُذف، لأن الملف لا يحوي أسرارًا أبدًا: { $keys }.

catalog-import-left-out = حُذف من الملف: { $keys }.

catalog-export-failed = لم يُحفظ ملف الخادم. افحص المجلد وجرّب من جديد.

catalog-not-signed-in = لم يُسجَّل الدخول إلى { $server }: لا كلمة مرور محفوظة لهذه الجلسة.

catalog-server-row = { $server }، { $host }

prompt-catalog-server = خادم الكتالوج

prompt-catalog-password-any = كلمة مرور خادم الكتالوج، Enter يلغي

prompt-save-catalog-server-file = حفظ الخادم في ملف باسم

prompt-open-catalog-server-file = ملف خادم الكتالوج المراد إضافته

chooser-catalog-server-files = ملفات خوادم الكتالوجات

## Choosing a saved server for a command.
catalog-pick-edit = تعديل أي خادم؟

catalog-pick-forget = نسيان أي خادم؟

catalog-pick-export = حفظ أي خادم في ملف؟

catalog-pick-forget-password = نسيان كلمة مرور أي خادم؟

catalog-pick-sign-out = تسجيل الخروج من أي خادم؟

## The starter list: known catalogs. Each help row says what to type;
## nothing is saved or contacted until its form is saved.
catalog-known-title = كتالوجات معروفة

catalog-known-gutenberg = Project Gutenberg: كلاسيكيات مجانية، بلا حساب. ينتهي كتالوجه القديم بصيغة XML في 2027.

catalog-known-standard-ebooks = Standard Ebooks: كلاسيكيات مجانية. يسجّل الداعمون الدخول ببريدهم الإلكتروني وأي كلمة بوصفها كلمة المرور.

catalog-known-calibre = خادم محتوى Calibre: اكتب مضيفه؛ المنفذ 8080، والمسار /opds.

catalog-known-calibre-web = Calibre-Web: اكتب مضيفه؛ المنفذ 8083، والمسار /opds.

catalog-known-kavita = Kavita: اكتب مضيفه ومفتاح OPDS الخاص بك، من إعدادات المستخدم فيه.

catalog-known-komga = Komga: اكتب مضيفه؛ المنفذ 25600، والمسار /opds/v1.2/catalog.

catalog-known-files = ملفات كتب على خادم ويب: اكتب عنوانه.

catalog-known-fill = ضع المضيف مكان HOST. هو في عنوان الكتالوج.

## The server form: its introduction, fields and choices. Each field is
## said as its label, then its value.
catalog-form-intro-new = إضافة خادم. Tab ينتقل بين الحقول، وEnter يختبر ويحفظ، وEscape يلغي.

catalog-form-intro-known = إضافة { $server }. Tab ينتقل بين الحقول، وEnter يختبر ويحفظ، وEscape يلغي.

catalog-form-intro-file = خادم من { $file }. راجعه؛ Enter يختبر ويحفظ، وEscape يلغي.

catalog-form-intro-edit = تعديل { $server }. Tab ينتقل بين الحقول، وEnter يختبر ويحفظ، وEscape يلغي.

catalog-form-cancelled = أُلغي. لم يُحفظ أي خادم.

catalog-form-cancelled-edit = أُلغي. { $server } لم يتغير.

catalog-form-name = الاسم

catalog-form-catalog = عنوان الكتالوج

catalog-form-user = اسم المستخدم

catalog-form-password = كلمة المرور

catalog-form-remember = تذكّر كلمة المرور

catalog-form-check-new = البحث بهدوء عن كتب جديدة

catalog-form-sync = عنوان مزامنة الموضع

catalog-form-same-login = المزامنة تستخدم تسجيل الدخول نفسه

catalog-form-sync-user = اسم مستخدم المزامنة

catalog-form-sync-password = كلمة مرور المزامنة

catalog-form-more = مزيد من الإعدادات

catalog-form-ca-file = ملف الشهادة

catalog-form-folder = مجلد التنزيلات

catalog-form-gap = الانتظار بين الطلبات، بالميلي ثانية

catalog-form-prefer-json = تفضيل صيغة الكتالوج الأحدث

catalog-form-search-all = التضمين في البحث في كل الكتالوجات

catalog-form-sync-match = مطابقة الكتب للمزامنة بحسب

catalog-form-sync-direction = اتجاه المزامنة

catalog-form-send-titles = إرسال عناوين الكتب إلى المزامنة

catalog-form-sync-basic = إرسال كلمة مرور المزامنة بصيغة Basic

catalog-form-plain-http = تسجيل الدخول من دون تشفير، الكتالوج

catalog-form-sync-plain-http = تسجيل الدخول من دون تشفير، المزامنة

catalog-form-home = على شبكتك الخاصة، الكتالوج

catalog-form-sync-home = على شبكتك الخاصة، المزامنة

catalog-form-digest = تسجيل دخول Digest متذكَّر، الكتالوج

catalog-form-sync-digest = تسجيل دخول Digest متذكَّر، المزامنة

catalog-form-on = مفعّل

catalog-form-off = متوقف

catalog-form-match-content = المحتوى

catalog-form-match-file-name = اسم الملف

catalog-form-direction-both = في الاتجاهين

catalog-form-direction-receive = الاستقبال فقط

catalog-form-direction-send = الإرسال فقط

catalog-form-password-saved = محفوظة؛ إن تُركت فارغة بقيت

catalog-form-address-kept = محفوظ سرًّا؛ إن تُرك فارغًا بقي

catalog-form-name-needed = الاسم مطلوب. اكتب اسمًا للخادم.

catalog-form-name-long = الاسم طويل جدًّا. استخدم 120 حرفًا على الأكثر.

catalog-form-address-key = { $host }، يحوي مفتاحًا

catalog-form-consents-off = أُوقف للعنوان الجديد: { $what }. عدّل الخادم لتشغيله من جديد.

catalog-address-too-long = العنوان طويل جدًّا. استخدم 1024 حرفًا على الأكثر.

catalog-form-user-bad = اسم المستخدم غير صالح: فيه حرف تحكم.

catalog-form-password-bad = كلمة المرور غير صالحة: 1024 حرفًا على الأكثر وبلا أحرف تحكم.

catalog-form-sync-user-bad = اسم مستخدم المزامنة غير صالح: بلا نقطتين رأسيتين وبلا أحرف مخفية.

catalog-form-ca-file-missing = ملف الشهادة غير موجود. اكتب مسار ملف PEM أو اتركه فارغًا.

catalog-form-folder-bad = مجلد التنزيلات غير صالح. اكتب مسارًا كاملًا يبدأ من محرك أو مشاركة، أو اتركه فارغًا.

catalog-form-folder-root = مجلد التنزيلات هو محرك كامل. اكتب مجلدًا داخله أو اتركه فارغًا.

catalog-form-folder-bad-name = اسم مجلد التنزيلات غير صالح. لا يستطيع Windows الإبقاء على جزء منه، أو هو طويل جدًّا.

catalog-form-gap-bad = الانتظار غير صالح. اكتب من 0 إلى 60000 ميلي ثانية.

catalog-address-doubled = مخططان في العنوان. اكتب https:// مرة واحدة ثم المضيف.

catalog-address-placeholder = لم يُكتب المضيف بعد. اكتب مضيف الخادم مكان HOST، ومفتاحك مكان KEY.

catalog-address-key-unsafe = المفتاح ليس في نهاية العنوان. استخدم بدلًا من ذلك اسم مستخدم الخادم وكلمة مروره، أو عنوانًا يكون المفتاح في نهايته.

## Testing the server as the form is saved.
catalog-testing = اختبار { $server }. Escape يوقف.

catalog-home-ask = هل هذا الخادم على شبكتك الخاصة؟ y أو n. { $host } عنوان خاص.

catalog-try-http-ask = تجربة { $host } من دون تشفير؟ y أو n. لم يعطِ ردًّا مشفرًا.

catalog-test-not-catalog = ليس كتالوجًا: { $server } أرسل شيئًا آخر. افحص العنوان.

catalog-test-password-needed = { $server } يحتاج كلمة مرور. اكتب اسم المستخدم وكلمة المرور.

catalog-test-weaker-sign-in = رُفض تسجيل دخول أضعف: كان { $server } يستخدم Digest من قبل ويطلب الآن Basic. إن تغير الخادم فأوقف تسجيل دخول Digest متذكَّر في مزيد من الإعدادات.

catalog-test-private-link = رُفض عنوان خاص: { $host } على شبكتك الخاصة.

catalog-test-refused = أوقف textweaver الاختبار: رد { $server } بطريقة لا يتبعها. افحص العنوان.

## Connecting.
catalog-loading = تحميل { $server }.

catalog-offline = لا شبكة. لم يُجلب شيء.

catalog-stopped = توقف.

catalog-sign-in-refused = رفض { $server } تسجيل الدخول. افحص اسم المستخدم وكلمة المرور بـتعديل خادم.

catalog-unreachable = لا رد من { $server }: { $reason } افحص العنوان أو جرّب لاحقًا.

catalog-not-a-catalog = ليس كتالوجًا: { $server } أرسل صفحة ويب. افحص العنوان بـتعديل خادم.

catalog-not-a-catalog-other = لا كتالوج ولا صفحة ويب: { $server } أرسل { $kind }. افحص العنوان بـتعديل خادم.

catalog-certificate-bad = شهادة { $server } غير موثوقة: { $reason } حدّد ملف شهادته بـتعديل خادم.

catalog-wait-asked = طلب { $server } الانتظار. ستُعاد المحاولة بعد { $seconds } ثانية.

catalog-redirect-refused = رُفضت إعادة التوجيه: قاد { $server } إلى عنوان غير مشفر. افحص العنوان بـتعديل خادم.

catalog-library-sign-in = تسجيل دخول المكتبة غير مدعوم بعد: { $server } يستخدم نوعًا ليس لدى textweaver. استخدم صفحته على الويب أو تطبيقه.

catalog-digest-unsupported = نموذج تسجيل الدخول غير مدعوم: { $server } يطلب نوعًا من Digest ليس لدى textweaver. افحص إعدادات تسجيل الدخول في الخادم.

catalog-other-host-sign-in = كتاب على خادم آخر: يطلب تسجيل دخول خاصًّا به. استخدم فتح صفحة الويب للوصول إليه.

## Browsing and search.
catalog-level-entered =
    { $title }، { $count ->
        [one] إدخال واحد
        [two] إدخالان
        [few] { $count } إدخالات
        [many] { $count } إدخالًا
       *[other] { $count } إدخال
    }.

catalog-level-empty = فارغ: { $title } لا يعرض شيئًا.

catalog-more-loading = تحميل المزيد من { $title }.

catalog-search-results =
    { $count ->
        [one] عُثر على كتاب واحد
        [two] عُثر على كتابين
        [few] عُثر على { $count } كتب
        [many] عُثر على { $count } كتابًا
       *[other] عُثر على { $count } كتاب
    } لـ{ $words }.

catalog-search-none = لم يُعثر على كتب لـ{ $words }. جرّب كلمات أقل.

catalog-search-all-none = لم يعثر أي كتالوج على كتب لـ{ $words }.

catalog-search-not-offered = لا بحث في { $server }. تصفح مستوياته بدلًا من ذلك.

catalog-search-all-skipped = تُخطي { $server }: { $reason } الكتالوجات الأخرى معروضة.

catalog-no-web-page = لا صفحة ويب لهذا الإدخال. وكتالوجه ليس فيه واحدة أيضًا.

catalog-no-reload = لا شيء لإعادة تحميله. افتح كتالوجًا أولًا.

prompt-catalog-search = البحث في { $server } عن، Enter يلغي

prompt-catalog-search-all = البحث في كل الكتالوجات عن، Enter يلغي

## A book's actions: protected, borrowed and sold titles, and formats.
catalog-book-protected = محمي: لا يمكن قراءة { $title } هنا. استخدم فتح صفحة الويب لاستعارته أو شرائه.

catalog-book-borrow = استعارة على الويب فقط: { $title }. استخدم فتح صفحة الويب.

catalog-book-buy = للبيع على الويب فقط: { $title }. استخدم فتح صفحة الويب.

catalog-unreadable-format-ask = حفظ ملف { $format } على أي حال؟ y أو n. لا يستطيع textweaver فتحه.

catalog-comic-pages = قصة مصورة بالصفحات: لا يقرأها textweaver. اختر صيغة أخرى أو استخدم فتح صفحة الويب.

## Downloads.
catalog-download-started = تنزيل { $title }.

catalog-download-progress = { $percent } بالمئة، { $title }.

catalog-download-done = نُزّل { $title } إلى { $folder }.

catalog-download-failed = فشل تنزيل { $title }: { $reason } جرّب من جديد من التنزيلات.

catalog-download-too-large = كبير جدًّا للتنزيل: { $title }. حجمه { $size } ميغابايت؛ ارفع أكبر تنزيل في إعدادات الكتالوجات.

catalog-download-large-ask = تنزيل { $size } ميغابايت؟ y أو n. { $title } أكبر من 500 ميغابايت.

catalog-plain-download-ask = رابط غير مشفر: { $title }؟ y أو n. من { $host }؛ لا يُرسل أي تسجيل دخول.

catalog-download-not-a-book = ليس كتابًا: جاء { $title } بوصفه { $kind }. لم يُحفظ شيء.

catalog-download-mismatch-ask = الإبقاء على { $title } على أي حال؟ y أو n. ليس ملف { $format } الذي ادعى أنه هو.

catalog-download-queued = في الانتظار في التنزيلات: { $title }.

catalog-downloads-empty = لا تنزيلات بعد. اختر كتابًا ثم تنزيل وقراءة.

catalog-downloads-waiting =
    { $count ->
        [one] تنزيل واحد ينتظر
        [two] تنزيلان ينتظران
        [few] { $count } تنزيلات تنتظر
        [many] { $count } تنزيلًا تنتظر
       *[other] { $count } تنزيل تنتظر
    } منذ المرة الماضية. ابدأها من التنزيلات.

catalog-download-cancel-ask = إلغاء تنزيل { $title }؟ y أو n

catalog-download-running-ask = إيقاف تنزيل { $title } والإغلاق؟ y أو n. تُحفظ التنزيلات المنتظرة للمرة القادمة.

catalog-download-newer = نسخة أحدث من { $title } في { $server }.

catalog-download-exists = نُزّل من قبل: { $title }. جارٍ فتحه.

## Checking quietly for new books.
catalog-check-ask =
    الاتصال بـ{ $server } من تلقاء نفسه؟ y أو n. سيبحث textweaver هناك حينئذ عن كتب جديدة من دون ضغط منك، بطلب واحد على الأكثر كل { $hours ->
        [one] ساعة
        [two] ساعتين
        [few] { $hours } ساعات
        [many] { $hours } ساعة
       *[other] { $hours } ساعة
    }.

catalog-check-first = تم أول فحص لـ{ $server }. يكتفي بتسجيل ما وجده؛ والفحوص التالية تبلغ عن الكتب الجديدة.

catalog-new-books =
    { $count ->
        [one] كتاب جديد واحد
        [two] كتابان جديدان
        [few] { $count } كتب جديدة
        [many] { $count } كتابًا جديدًا
       *[other] { $count } كتاب جديد
    } في { $server }.

catalog-new-books-none = لا كتب جديدة في { $server }.

catalog-newer-copies =
    { $count ->
        [one] نسخة أحدث واحدة
        [two] نسختان أحدث
        [few] { $count } نسخ أحدث
        [many] { $count } نسخة أحدث
       *[other] { $count } نسخة أحدث
    } في { $server }. نزّلها من صفها.

catalog-shelves-changed =
    { $count ->
        [one] تغير رف واحد
        [two] تغير رفان
        [few] تغيرت { $count } رفوف
        [many] تغير { $count } رفًّا
       *[other] تغير { $count } رف
    } في { $server }.

catalog-check-needs-password = تُخطي الفحص الهادئ لـ{ $server }: لا كلمة مرور محفوظة قيد الاستخدام. سجّل الدخول بنفسك أو احفظ واحدة بـتعديل خادم.

catalog-check-asks-each-time = تُخطي الفحص الهادئ لـ{ $server }: يطلب كلمة المرور كل مرة.

catalog-check-stopped = توقفت الفحوص الهادئة لـ{ $server }: رُفضت كلمة مروره. سجّل الدخول بنفسك لاستئنافها.

catalog-check-unavailable = لا فحص هادئ لـ{ $server }: هو للاستخدام البشري فقط. تصفحه بـالكتالوجات.

catalog-check-unreachable = تعذر الوصول إلى { $server }. سيحاول الفحص الهادئ لاحقًا.

catalog-check-skipped = تُخطي الفحص الهادئ لـ{ $server }. افتحه في الكتالوجات لمعرفة السبب.

catalog-check-declined = الفحص الهادئ متوقف لـ{ $server }.

catalog-check-now-started =
    { $count ->
        [one] فحص كتالوج واحد بحثًا عن كتب جديدة.
        [two] فحص كتالوجين بحثًا عن كتب جديدة.
        [few] فحص { $count } كتالوجات بحثًا عن كتب جديدة.
        [many] فحص { $count } كتالوجًا بحثًا عن كتب جديدة.
       *[other] فحص { $count } كتالوج بحثًا عن كتب جديدة.
    }

catalog-check-now-done =
    { $count ->
        [one] فُحص كتالوج واحد.
        [two] فُحص كتالوجان.
        [few] فُحصت { $count } كتالوجات.
        [many] فُحص { $count } كتالوجًا.
       *[other] فُحص { $count } كتالوج.
    }

catalog-check-now-none = تعذر فحص أي كتالوج الآن.

catalog-check-now-skipped =
    { $count ->
        [one] تُخطي واحد
        [two] تُخطي اثنان
        [few] تُخطي { $count }
        [many] تُخطي { $count }
       *[other] تُخطي { $count }
    }: { $reason ->
        [each-time] يطلب كلمة المرور كل مرة
        [password] لا كلمة مرور محفوظة قيد الاستخدام
        [people] للاستخدام البشري فقط
        [address] تغير عنوانه
        [stopped] رُفضت كلمة مروره
        [plain] تسجيل الدخول عبر HTTP غير المشفر غير مسموح
       *[other] غير جاهز الآن
    }.

name-catalog-new-since =
    جديد منذ زيارتي الأخيرة، { $count ->
        [one] كتاب واحد
        [two] كتابان
        [few] { $count } كتب
        [many] { $count } كتابًا
       *[other] { $count } كتاب
    }

name-catalog-new-since-title = جديد منذ زيارتي الأخيرة

name-catalog-row-new-books =
    { $count ->
        [one] كتاب جديد واحد
        [two] كتابان جديدان
        [few] { $count } كتب جديدة
        [many] { $count } كتابًا جديدًا
       *[other] { $count } كتاب جديد
    }

## Position sync.
position-sync-signed-in = سُجّل الدخول إلى مزامنة { $server }.

position-sync-sent = أُرسل الموضع إلى { $server }.

position-sync-up-to-date = الموضع محدّث مع { $server }.

position-sync-ahead-ask = الانتقال إلى الفصل { $chapter }، كما على { $device }؟ y أو n

position-sync-behind-ask = الرجوع إلى الفصل { $chapter } من { $device }؟ y أو n

position-sync-moved = عند الفصل { $chapter }، كما على { $device }.

position-sync-not-found = موضع { $device } غير موجود هنا. بقيت حيث كنت.

position-sync-offer-dropped = عُرض موضع من { $device }. مزامنة موضعي الآن تعرضه.

position-sync-none = لا موضع على { $server } لهذا الكتاب بعد.

position-sync-off = مزامنة الموضع متوقفة لهذا الكتاب. شغّلها بـمزامنة الموضع لهذا الكتاب.

position-sync-no-server = لا خادم مزامنة لهذا الكتاب. اختر واحدًا بـمزامنة الموضع لهذا الكتاب.

position-sync-record-untrusted = لا مزامنة: سجل تنزيل هذا الكتاب غير موثوق أو غير مقروء. اختر مثل الكتب الأخرى في مزامنة الموضع لهذا الكتاب لمزامنته.

position-sync-failed = لم يُرسل الموضع إلى { $server }: { $reason } سيُرسل من جديد لاحقًا.

position-sync-unreachable = تعذر الوصول إلى مزامنة { $server }. الموضع محفوظ هنا؛ سيُرسل لاحقًا.

position-sync-refused = رفض { $server } تسجيل الدخول إلى المزامنة. افحص اسم مستخدم المزامنة بـتعديل خادم.

position-sync-no-fingerprint = لم يُرسل موضع: تعذرت قراءة هذا الكتاب لأخذ بصمته. جرّب المطابقة باسم الملف في تعديل خادم.

position-sync-pending =
    { $count ->
        [one] موضع واحد ينتظر
        [two] موضعان ينتظران
        [few] { $count } مواضع تنتظر
        [many] { $count } موضعًا تنتظر
       *[other] { $count } موضع تنتظر
    } الإرسال.

position-sync-book-set = { $title } يُزامن مع { $server }.

position-sync-book-none = { $title } لا يُزامن مع أي خادم.

position-sync-book-sample = لا مزامنة للعيّنة. نزّل الكتاب كاملًا لمزامنته.

position-sync-book-not-kept = لم يُحفظ الاختيار: تعذرت كتابة سجل تنزيل { $title }.

position-sync-not-matched = الكتاب غير موجود على { $server } بحسب محتواه. جرّب المطابقة باسم الملف في تعديل خادم.

position-sync-receive-only = الإرسال متوقف لـ{ $server }: يستقبل فقط.

position-sync-ahead-page-ask = الانتقال إلى الصفحة { $page }، كما على { $device }؟ y أو n

position-sync-behind-page-ask = الرجوع إلى الصفحة { $page } من { $device }؟ y أو n

position-sync-moved-page = عند الصفحة { $page }، كما على { $device }.

position-sync-ahead-percent-ask = الانتقال إلى { $percent } بالمئة، كما على { $device }؟ y أو n

position-sync-behind-percent-ask = الرجوع إلى { $percent } بالمئة من { $device }؟ y أو n

position-sync-moved-percent = عند { $percent } بالمئة، كما على { $device }.

position-sync-rejected = رفض { $server } الموضع: { $reason } افحص عنوان المزامنة بـتعديل خادم.

position-sync-no-address = لا عنوان مزامنة لـ{ $server }. أضف واحدًا بـتعديل خادم.

position-sync-secret-unreadable = لم يُقرأ عنوان مزامنة { $server }: لم يُعدْه مخزن بيانات الاعتماد. افتح قفله ثم جرّب من جديد.

position-sync-address-bad = عنوان مزامنة { $server } غير صالح. صحّحه بـتعديل خادم.

position-sync-changed-not-moved = تغيرت إعدادات المزامنة. لم يتحرك شيء.

position-sync-changed-not-saved = تغيرت إعدادات المزامنة. لم يُحفظ شيء.

position-sync-user-bad = اسم مستخدم المزامنة لا يصلح للإرسال: { $server }. أزل أي نقطتين رأسيتين أو حرف مخفي بـتعديل خادم.

name-position-sync-row-off = لا مزامنة لهذا الكتاب

name-position-sync-row-default = مثل الكتب الأخرى

name-position-sync-other-device = جهاز آخر

## The command line: tw catalog and tw position.
catalog-download-none-chosen = لم يُختر كتاب للتنزيل.

catalog-download-no-such-format = لا ملف { $format } معروض لـ{ $title }.

catalog-download-people-only = لم يُنزَّل: { $server } للاستخدام البشري فقط. اختر كل كتاب بنفسك.

catalog-download-copy-failed = لم يُنسخ الكتاب إلى هناك. يبقى التنزيل في مجلده الخاص.

position-sync-send-only = الاستقبال متوقف لـ{ $server }: يرسل فقط.

position-sync-pull-stays = بقي الموضع هنا.

position-sync-pull-would-go = الجلب كان سينتقل إلى هناك.

position-sync-pull-would-stay = الجلب كان سيُبقي الموضع هنا.

position-sync-push-further = لم يُرسل: عند { $server } موضع أبعد.

position-sync-push-no-fetch = لا جلب: المزامنة مضبوطة على الإرسال فقط.

position-sync-push-unweighed = لم يُرسل: موضع { $device } على { $server } غير موجود في هذا الكتاب.

position-sync-check-failed = فشل فحص المزامنة: لم يرد { $server } كما ينبغي.

position-sync-status-chapter = عند { $server } الفصل { $chapter }. من { $device }.

position-sync-status-page = عند { $server } الصفحة { $page }. من { $device }.

position-sync-status-percent = عند { $server } { $percent } بالمئة. من { $device }.
