class SedaStrings {
  final String lang;
  const SedaStrings(this.lang);
  bool get isFa => lang == 'fa';

  String get appName => isFa ? 'صدا استودیو' : 'Seda Studio';
  String get subtitle => isFa ? 'یادداشت‌برداری هوشمند جلسات و کلاس‌ها' : 'Smart voice notes & speaker transcripts';
  String get engineReady => isFa ? 'موتور عصبی راست آماده' : 'Neural Rust Engine Ready';
  String get engineConnecting => isFa ? 'در حال آماده‌سازی موتور...' : 'Preparing engine...';

  // Home
  String get searchHint => isFa ? 'جستجو در عنوان یا متن صحبت‌ها...' : 'Search titles or transcript text...';
  String get catAll => isFa ? 'همه' : 'All';
  String get catMeeting => isFa ? 'جلسه' : 'Meeting';
  String get catClass => isFa ? 'کلاس' : 'Class';
  String get catInterview => isFa ? 'مصاحبه' : 'Interview';
  String get catNote => isFa ? 'یادداشت' : 'Note';
  String get startRecord => isFa ? 'شروع ضبط' : 'Record';
  String get importFile => isFa ? 'آپلود فایل' : 'Import';
  String get tryDemo => isFa ? 'جلسه نمونه چندنفره' : 'Try Demo Meeting';
  String get emptyTitle => isFa ? 'هنوز یادداشت صوتی ثبت نشده' : 'No voice notes yet';
  String get emptyDesc => isFa
      ? 'دکمه ضبط را بزنید تا صحبت افراد به‌صورت خودکار جدا و تبدیل به متن شود.'
      : 'Tap Record to separate speakers and transcribe automatically.';
  String get speakersLabel => isFa ? 'گوینده' : 'speakers';
  String get turnsLabel => isFa ? 'بخش' : 'turns';
  String get deleteConfirmTitle => isFa ? 'حذف جلسه' : 'Delete Session';
  String get deleteConfirmBody => isFa ? 'آیا از حذف این جلسه اطمینان دارید؟' : 'Are you sure you want to delete this session?';
  String get cancel => isFa ? 'انصراف' : 'Cancel';
  String get delete => isFa ? 'حذف' : 'Delete';
  String get save => isFa ? 'ذخیره' : 'Save';

  // Status
  String statusLabel(String status) {
    switch (status) {
      case 'completed':
        return isFa ? 'آماده' : 'Ready';
      case 'processing':
        return isFa ? 'در حال تحلیل' : 'Analyzing';
      case 'failed':
        return isFa ? 'خطا' : 'Error';
      default:
        return isFa ? 'در صف' : 'Queued';
    }
  }

  // Recording
  String get newRecording => isFa ? 'ضبط زنده' : 'Live Recording';
  String get titleHint => isFa ? 'عنوان جلسه یا کلاس...' : 'Session or class title...';
  String get spokenLanguage => isFa ? 'زبان گفتار' : 'Language';
  String get langAuto => isFa ? 'خودکار' : 'Auto';
  String get langFa => isFa ? 'فارسی' : 'Persian';
  String get langEn => isFa ? 'انگلیسی' : 'English';
  String get speakerCount => isFa ? 'تعداد افراد' : 'Speakers';
  String get autoDetect => isFa ? 'تشخیص خودکار' : 'Auto detect';
  String get stateIdle => isFa ? 'آماده برای شروع ضبط' : 'Ready to record';
  String get stateLive => isFa ? 'در حال ضبط...' : 'Recording live...';
  String get statePaused => isFa ? 'متوقف شده' : 'Paused';
  String get highlightMark => isFa ? 'هایلایت' : 'Highlight';
  String get finishAnalyze => isFa ? 'پایان و تحلیل' : 'Done';
  String get pause => isFa ? 'مکث' : 'Pause';
  String get resume => isFa ? 'ادامه' : 'Resume';
  String get micDenied => isFa ? 'دسترسی به میکروفون داده نشد.' : 'Microphone permission was denied.';
  String get quickNoteHint => isFa ? 'یادداشت سریع حین ضبط...' : 'Quick note while recording...';

  // Session Detail
  String get processingTitle => isFa ? 'در حال تفکیک افراد و تبدیل به متن' : 'Separating speakers & transcribing';
  String get allSpeakers => isFa ? 'همه' : 'All';
  String get highlightedOnly => isFa ? 'هایلایت‌ها' : 'Highlights';
  String get manageSpeakers => isFa ? 'گویندگان' : 'Speakers';
  String get rediarize => isFa ? 'تفکیک مجدد' : 'Re-diarize';
  String get insights => isFa ? 'تحلیل' : 'Insights';
  String get exportTitle => isFa ? 'خروجی و اشتراک‌گذاری' : 'Export & Share';
  String get editSegment => isFa ? 'ویرایش متن' : 'Edit text';
  String get addNote => isFa ? 'یادداشت' : 'Note';
  String get noteHint => isFa ? 'یادداشت کوتاه برای این بخش...' : 'Add a short note...';
  String get renameLabel => isFa ? 'نام نمایشی' : 'Display Name';
  String get roleHint => isFa ? 'نقش (مثلاً: استاد)' : 'Role (e.g. Professor)';
  String get saveVoiceprint => isFa ? 'ذخیره اثر صدا' : 'Save Voiceprint';
  String get mergeSpeakers => isFa ? 'ادغام دو گوینده' : 'Merge Speakers';
  String get mergeFrom => isFa ? 'از' : 'From';
  String get mergeInto => isFa ? 'به داخل' : 'Into';
  String get mergeBtn => isFa ? 'ادغام' : 'Merge';
  String get sensitivity => isFa ? 'حساسیت تشخیص افراد' : 'Speaker split sensitivity';
  String get runRediarize => isFa ? 'اجرای تفکیک مجدد' : 'Run Re-diarize';
  String get talkShare => isFa ? 'سهم صحبت هر نفر' : 'Talk Time Share';
  String get summary => isFa ? 'خلاصه و نکات کلیدی' : 'Summary Highlights';
  String get actions => isFa ? 'اقدامات و پیگیری‌ها' : 'Action Items';
  String get questions => isFa ? 'سؤالات مطرح‌شده' : 'Questions';
  String get keywords => isFa ? 'کلیدواژه‌ها' : 'Keywords';
  String get copy => isFa ? 'کپی' : 'Copy';
  String get copied => isFa ? 'کپی شد' : 'Copied';
  String get share => isFa ? 'اشتراک‌گذاری' : 'Share';
  String get words => isFa ? 'کلمه' : 'words';
  String get noMatches => isFa ? 'موردی با این فیلتر یافت نشد.' : 'No matching segments.';

  // Voiceprints
  String get voiceprintsTitle => isFa ? 'اثر صداها' : 'Voiceprints';
  String get voiceprintsDesc => isFa
      ? 'صدای افراد را ذخیره کنید تا در جلسات بعدی خودکار شناسایی شوند.'
      : 'Save voices once to recognize speakers automatically.';
  String get enrollName => isFa ? 'نام فرد (مثلاً: دکتر رضایی)' : 'Name (e.g. Dr. Rezaei)';
  String get recordSample => isFa ? 'ضبط نمونه ۵ ثانیه‌ای' : 'Record 5s Sample';
  String get stopEnroll => isFa ? 'توقف و ثبت' : 'Stop & Save';
  String get uploadSample => isFa ? 'آپلود نمونه صدا' : 'Upload Sample';
  String get emptyVoiceprints => isFa ? 'هنوز اثر صدایی ثبت نشده است.' : 'No voiceprints saved yet.';
  String get voiceprintSaved => isFa ? 'اثر صدا با موفقیت ذخیره شد.' : 'Voiceprint saved.';

  // Settings
  String get settingsTitle => isFa ? 'تنظیمات' : 'Settings';
  String get appearance => isFa ? 'ظاهر و زبان' : 'Appearance & Language';
  String get paperLight => isFa ? 'کاغذی روشن' : 'Warm Paper';
  String get modernDark => isFa ? 'تاریک مدرن' : 'Modern Dark';
  String get modelsTitle => isFa ? 'مدل‌های گفتار به متن (آفلاین)' : 'Offline Speech Packs (TinyASR)';
  String get installed => isFa ? 'نصب‌شده' : 'Installed';
  String get active => isFa ? 'فعال' : 'Active';
  String get download => isFa ? 'دانلود' : 'Download';
  String get downloading => isFa ? 'در حال دانلود...' : 'Downloading...';
  String get activate => isFa ? 'انتخاب' : 'Activate';
  String get diarizationSettings => isFa ? 'تشخیص عصبی گویندگان' : 'Neural Speaker Diarization';
  String get savedToast => isFa ? 'ذخیره شد' : 'Saved';
  String get neuralBadge => isFa ? 'تشخیص عصبی گویندگان فعال' : 'Neural diarization active';
  String get searchInTranscript => isFa ? 'جستجو در متن جلسه...' : 'Search in transcript...';
  String get reassignSpeaker => isFa ? 'تغییر گوینده این بخش' : 'Reassign speaker';
  String get copiedSegment => isFa ? 'متن کپی شد' : 'Copied to clipboard';
  String get switchTheme => isFa ? 'تغییر تم روشن/تیره' : 'Toggle light/dark theme';
  String get processingBadge => isFa ? 'در حال پردازش...' : 'Processing...';
}
