### Book catalogs, beta 7: browsing a catalog, its books and their details.

## The words of a book's row that are not the catalog's (R8).
name-catalog-row-protected = محمي

name-catalog-row-borrow = استعارة

name-catalog-row-buy = شراء

name-catalog-row-subscribe = اشتراك

name-catalog-row-sample = عيّنة

name-catalog-row-downloaded = منزَّل

name-catalog-row-newer = نسخة أحدث

name-catalog-row-and-others = وآخرون

name-catalog-row-untitled = بلا عنوان

name-catalog-row-count =
    { $count ->
        [one] إدخال واحد
        [two] إدخالان
        [few] { $count } إدخالات
        [many] { $count } إدخالًا
       *[other] { $count } إدخال
    }

## The rows of a level and of the servers list besides the books.
name-catalog-more = المزيد، الصفحة { $page }

name-catalog-sort-filter = الترتيب والتصفية

name-catalog-facet = { $group }: { $facet }

name-catalog-facet-chosen = { $group }: { $facet }، مختار

name-catalog-sync-only = مزامنة الموضع فقط

name-catalog-search-all-row = { $server }: { $row }

name-catalog-skipped-row = تُخطي { $server }: { $reason }

name-catalog-stopped-row = توقف { $server }: لم يُستعلم عنه.

name-catalog-search-all-title = البحث في كل الكتالوجات عن { $words }

name-catalog-sort-filter-title = الترتيب والتصفية، { $title }

## A book's actions.
name-catalog-download-read = تنزيل وقراءة

name-catalog-download-later = تنزيل لوقت لاحق

name-catalog-other-formats = صيغ أخرى

name-catalog-details = التفاصيل

name-catalog-web-page = فتح صفحة الويب

name-catalog-download-sample = تنزيل العيّنة

name-catalog-download-newer = تنزيل النسخة الأحدث

name-catalog-format = { $format }

name-catalog-format-size = { $format }، { $size } ميغابايت

name-catalog-formats-title = صيغ أخرى، { $title }

name-catalog-details-title = التفاصيل، { $title }

## A book's details, one fact a row, in the spec's order (D7, D8).
name-catalog-fact-title = العنوان: { $title }

name-catalog-fact-author = المؤلف: { $author }

name-catalog-fact-series = السلسلة: { $series }

name-catalog-fact-series-number = السلسلة: { $series }، رقم { $number }

name-catalog-fact-formats = الصيغ: { $formats }

name-catalog-fact-formats-none = الصيغ: لا شيء مذكور

name-catalog-fact-language = اللغة: { $language }

name-catalog-fact-language-none = اللغة: غير مذكورة

name-catalog-fact-publisher = الناشر: { $publisher }

name-catalog-fact-published = تاريخ النشر: { $date }

name-catalog-fact-price = السعر: { $value } { $currency }

name-catalog-fact-protection = الحماية: { $kind }

name-catalog-protection-none = لا شيء مذكور.

name-catalog-protection-lcp = Readium LCP

name-catalog-protection-adobe = Adobe

name-catalog-protection-other = نوع لا يستطيع textweaver فتحه

name-catalog-fact-accessibility = إمكانية الوصول، بحسب الناشر: { $facts }

name-catalog-accessibility-none = إمكانية الوصول: لا معلومات متاحة.

name-catalog-fact-a11y-summary = ملخص إمكانية الوصول: { $summary }

name-catalog-fact-conformance = المطابقة: { $list }

name-catalog-fact-certified = شهادة من { $name }

name-catalog-fact-summary = الملخص: { $summary }

name-catalog-fact-subjects = الموضوعات: { $subjects }

name-catalog-fact-catalog = الكتالوج: { $server }، { $host }

## The publisher's accessibility statements, worded as the W3C display
## guide words them; each pair says yes, then no.
name-catalog-a11y-appearance = يمكن تغيير النص والتخطيط

name-catalog-a11y-appearance-no = لا يمكن تغيير النص والتخطيط

name-catalog-a11y-read-aloud = يمكن قراءته بصوت عالٍ أو بطريقة برايل

name-catalog-a11y-read-aloud-no = غير مقروء كليًّا بصوت عالٍ أو بطريقة برايل

name-catalog-a11y-audio = فيه صوت مسجل مسبقًا

name-catalog-a11y-audio-no = لا صوت مسجلًا مسبقًا

name-catalog-a11y-standards = يستوفي معايير إمكانية الوصول

name-catalog-a11y-standards-no = لا يدّعي استيفاء معايير إمكانية الوصول

name-catalog-a11y-toc = فيه جدول محتويات

name-catalog-a11y-toc-no = لا جدول محتويات

name-catalog-a11y-pages = فيه تنقل بالصفحات

name-catalog-a11y-pages-no = لا تنقل بالصفحات

name-catalog-a11y-index = فيه فهرس

name-catalog-a11y-index-no = لا فهرس

name-catalog-a11y-math = الرياضيات مقروءة

name-catalog-a11y-math-no = الرياضيات غير مقروءة

name-catalog-a11y-images = الصور موصوفة

name-catalog-a11y-images-no = الصور غير موصوفة

name-catalog-a11y-no-hazards = لا مخاطر

name-catalog-a11y-hazards = المخاطر: { $list }

name-catalog-hazard-flashing = وميض

name-catalog-hazard-motion = محاكاة حركة

name-catalog-hazard-sound = صوت

name-catalog-hazard-unknown = خطر لا يعرفه textweaver

name-catalog-conformance = EPUB Accessibility { $epub }، WCAG { $wcag } المستوى { $level }

name-catalog-conformance-unknown = معيار لا يعرفه textweaver

## Browsing.
catalog-too-long = أطول من أن يُعرض كاملًا: { $title }. استخدم البحث.

catalog-place-gone = الموضع المحفوظ اختفى: العودة إلى { $title }.

catalog-server-changed = تغير { $server }: أُعيد فتحه من البداية.

catalog-none-open = لا كتالوج مفتوحًا. افتح واحدًا أولًا بـالكتالوجات.

catalog-level-entered-unit =
    { $title }، { $unit ->
        [books] { $count ->
            [one] كتاب واحد
            [two] كتابان
            [few] { $count } كتب
            [many] { $count } كتابًا
           *[other] { $count } كتاب
        }
        [groups] { $count ->
            [one] مجموعة واحدة
            [two] مجموعتان
            [few] { $count } مجموعات
            [many] { $count } مجموعة
           *[other] { $count } مجموعة
        }
       *[entries] { $count ->
            [one] إدخال واحد
            [two] إدخالان
            [few] { $count } إدخالات
            [many] { $count } إدخالًا
           *[other] { $count } إدخال
        }
    }.

catalog-home-server-ask = هل { $server } على شبكتك الخاصة؟ y أو n. { $host } عنوان خاص.

catalog-plain-link-ask = اتباع رابط غير مشفر؟ y أو n. لا يُرسل معه أي تسجيل دخول.

catalog-no-address = لا عنوان كتالوج لـ{ $server }. أضف واحدًا بـتعديل خادم.

catalog-user-missing = لا اسم مستخدم لـ{ $server }: يطلب تسجيل دخول. أضف واحدًا بـتعديل خادم.

catalog-book-sample = عيّنة فقط: { $title } جزء من كتاب. نزّل العيّنة أو استخدم فتح صفحة الويب.

catalog-web-page-ask = فتح صفحة الويب على { $host }؟ y أو n

catalog-link-refused = رُفض الرابط: قاد { $server } إلى حيث لا يجب أن يذهب مفتاحه أو تسجيل دخوله. لم يُرسل شيء.

catalog-weaker-sign-in = حُجب تسجيل الدخول: طلب { $server } كلمة المرور بلا تشفير. لم يُرسل شيء.

catalog-sign-in-unsupported = نوع تسجيل الدخول غير مدعوم: { $server } يطلب نوعًا ليس لدى textweaver. استخدم صفحته على الويب أو تطبيقه.

catalog-searching = البحث في { $server }.

catalog-book-subscribe = للمشتركين، على الويب فقط: { $title }. استخدم فتح صفحة الويب.

catalog-search-all-asks = تُخطي { $server }: عنده سؤال يجب الرد عليه أولًا. افتحه من الكتالوجات.

catalog-search-no-words = لا كلمات للبحث. اكتب كلمة أو اثنتين.

catalog-search-too-long = كلمات بحث أكثر من اللازم. اكتب أقل.

prompt-catalog-search-any = البحث في الكتالوج عن، Enter يلغي

catalog-search-all-stale = تغير { $server } منذ هذا البحث. ابحث من جديد في كل الكتالوجات لترى كتبه.

catalog-address-changed = تغير العنوان: { $server }. افتحه من الكتالوجات للرد عن العنوان الجديد.

## What came instead of a catalog, for catalog-not-a-catalog-other.
name-catalog-kind-empty = ردًّا فارغًا

name-catalog-kind-pdf = ملف PDF

name-catalog-kind-archive = أرشيفًا مضغوطًا

name-catalog-kind-xml = نوعًا آخر من XML

name-catalog-kind-json = نوعًا آخر من JSON

name-catalog-kind-other = شيئًا آخر
