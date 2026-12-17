### Book catalogs, beta 7: downloads, the Downloads list, and the record beside the books.

## The Downloads list: each row leads with its state in words.
name-catalog-download-row-waiting = في الانتظار. { $title }.

name-catalog-download-row-asking = ينتظر ردك. { $title }. Enter يرد.

name-catalog-download-row-password = ينتظر كلمة مرورك. { $title }. Enter يكتبها.

name-catalog-download-row-stale = تغير الخادم. { $title }. Enter يعيد المحاولة.

name-catalog-download-row-stale-final = تغير الخادم. { $title }. اخترْه من جديد في كتالوجه.

name-catalog-download-row-held = لم يبدأ. { $title }. Enter يبدؤه.

name-catalog-download-row-starting = يبدأ. { $title }.

name-catalog-download-row-percent = { $percent } بالمئة. { $title }.

name-catalog-download-row-size = { $size } ميغابايت حتى الآن. { $title }.

name-catalog-download-row-done = تم. { $title }. Enter يقرؤه.

name-catalog-download-row-ready = جاهز. Enter للقراءة. { $title }.

name-catalog-download-row-choose-again = يُختار من جديد. { $title }. رابطه لا يُحفظ بين التشغيلات.

name-catalog-download-row-saved = محفوظ. { $title }. لا يستطيع textweaver فتحه.

name-catalog-download-row-failed = فشل. { $title }. { $reason } Enter يعيد المحاولة.

name-catalog-download-row-stopped = متوقف. { $title }. Enter يعيد المحاولة.

name-catalog-download-clear = مسح التنزيلات المنتهية

## A sample's title, in rows and lines: never the book itself.
name-catalog-download-sample-title = عيّنة: { $title }

## What came in place of a book.
name-catalog-kind-web-page = صفحة ويب

name-catalog-kind-picture = صورة

name-catalog-kind-text = نصًّا عاديًّا

## Downloading.
catalog-download-started-format = تنزيل { $title } بصيغة { $format }.

catalog-download-ready = جاهز. Enter للقراءة. { $title }، في التنزيلات.

catalog-download-later-done = نُزّل { $title }. هو في قائمة القراءة.

catalog-download-exists-later = نُزّل من قبل: { $title }. اقرأه من المكتبة.

catalog-download-already-queued = موجود في التنزيلات: { $title }.

catalog-download-stale = تغير الخادم: { $server }. اختر الكتاب من جديد في كتالوجه.

catalog-downloads-dropped = أُسقطت التنزيلات: تغير { $server }. اختر الكتب من جديد في كتالوجه.

catalog-download-no-folder = لم يُحفظ: لا مجلد بيانات للكتب هنا. شغّل textweaver بشكل عادي للتنزيل.

catalog-download-none = لا ملف للتنزيل: { $title }. استخدم فتح صفحة الويب.

catalog-download-password-needed = كلمة المرور مطلوبة: { $server } يطلب واحدة لتنزيل { $title }. افتح التنزيلات واضغط Enter عليه.

catalog-download-waiting-answer = ينتظر ردك: { $title }. افتح التنزيلات واضغط Enter عليه.

catalog-download-private-link-ask = رابط إلى شبكتك الخاصة: { $title }؟ y أو n. { $host } عنوان خاص.

catalog-download-link-not-kept = اختر { $title } من جديد في كتالوجه: رابطه الكامل لا يُحفظ بين التشغيلات.

catalog-record-set-aside = سجل التنزيل غير مقروء: { $server }. حُفظ باسم { $name }؛ وبدأ سجل جديد.

catalog-downloads-set-aside = قائمة التنزيلات المحفوظة غير مقروءة. حُفظت باسم { $name }؛ وبدأت قائمة جديدة.

catalog-downloads-choose-again =
    { $count ->
        [one] تنزيل واحد يُختار من جديد. لم يُحفظ رابطه بين التشغيلات.
        [two] تنزيلان يُختاران من جديد. لم يُحفظ رابطاهما بين التشغيلات.
        [few] { $count } تنزيلات تُختار من جديد. لم تُحفظ روابطها بين التشغيلات.
        [many] { $count } تنزيلًا تُختار من جديد. لم تُحفظ روابطها بين التشغيلات.
       *[other] { $count } تنزيل تُختار من جديد. لم تُحفظ روابطها بين التشغيلات.
    }

catalog-downloads-cleared =
    { $count ->
        [one] مُسح تنزيل واحد منتهٍ.
        [two] مُسح تنزيلان منتهيان.
        [few] مُسحت { $count } تنزيلات منتهية.
        [many] مُسح { $count } تنزيلًا منتهيًا.
       *[other] مُسح { $count } تنزيل منتهٍ.
    }

catalog-downloads-nothing-to-clear = لا شيء منتهٍ لمسحه.

catalog-download-removed = أُزيل من التنزيلات: { $title }. الملف المحفوظ من قبل يبقى.

catalog-download-still-running = { $title } ما زال قيد التنزيل.

catalog-folder-not-full-path = لم يتغير: يجب أن يكون مجلد التنزيلات مسارًا كاملًا يبدأ من محرك أو مشاركة، أو فارغًا.

catalog-folder-root = لم يتغير: اختر مجلدًا داخل المحرك أو المشاركة، لا المحرك نفسه.

catalog-folder-bad-name = لم يتغير: في مجلد التنزيلات اسم أو حرف لا يستطيع Windows الإبقاء عليه، أو هو طويل جدًّا.

catalog-download-folder-moved = تذهب التنزيلات الآن إلى { $folder }؛ ويبقى المجلد القديم في المكتبة.
