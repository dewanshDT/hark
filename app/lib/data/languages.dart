import 'package:flutter/foundation.dart';

import 'models.dart';

@immutable
class LanguageName {
  const LanguageName(this.native, this.english);
  final String native;
  final String english;
}

const _names = <String, LanguageName>{
  'en': LanguageName('English', 'English'),
  'zh': LanguageName('中文', 'Chinese'),
  'de': LanguageName('Deutsch', 'German'),
  'es': LanguageName('Español', 'Spanish'),
  'ru': LanguageName('Русский', 'Russian'),
  'ko': LanguageName('한국어', 'Korean'),
  'fr': LanguageName('Français', 'French'),
  'ja': LanguageName('日本語', 'Japanese'),
  'pt': LanguageName('Português', 'Portuguese'),
  'tr': LanguageName('Türkçe', 'Turkish'),
  'pl': LanguageName('Polski', 'Polish'),
  'ca': LanguageName('Català', 'Catalan'),
  'nl': LanguageName('Nederlands', 'Dutch'),
  'ar': LanguageName('العربية', 'Arabic'),
  'sv': LanguageName('Svenska', 'Swedish'),
  'it': LanguageName('Italiano', 'Italian'),
  'id': LanguageName('Bahasa Indonesia', 'Indonesian'),
  'hi': LanguageName('हिन्दी', 'Hindi'),
  'fi': LanguageName('Suomi', 'Finnish'),
  'vi': LanguageName('Tiếng Việt', 'Vietnamese'),
  'he': LanguageName('עברית', 'Hebrew'),
  'uk': LanguageName('Українська', 'Ukrainian'),
  'el': LanguageName('Ελληνικά', 'Greek'),
  'ms': LanguageName('Bahasa Melayu', 'Malay'),
  'cs': LanguageName('Čeština', 'Czech'),
  'ro': LanguageName('Română', 'Romanian'),
  'da': LanguageName('Dansk', 'Danish'),
  'hu': LanguageName('Magyar', 'Hungarian'),
  'ta': LanguageName('தமிழ்', 'Tamil'),
  'no': LanguageName('Norsk', 'Norwegian'),
  'th': LanguageName('ไทย', 'Thai'),
  'ur': LanguageName('اردو', 'Urdu'),
  'hr': LanguageName('Hrvatski', 'Croatian'),
  'bg': LanguageName('Български', 'Bulgarian'),
  'lt': LanguageName('Lietuvių', 'Lithuanian'),
  'la': LanguageName('Latina', 'Latin'),
  'mi': LanguageName('Te Reo Māori', 'Maori'),
  'ml': LanguageName('മലയാളം', 'Malayalam'),
  'cy': LanguageName('Cymraeg', 'Welsh'),
  'sk': LanguageName('Slovenčina', 'Slovak'),
  'te': LanguageName('తెలుగు', 'Telugu'),
  'fa': LanguageName('فارسی', 'Persian'),
  'lv': LanguageName('Latviešu', 'Latvian'),
  'bn': LanguageName('বাংলা', 'Bengali'),
  'sr': LanguageName('Српски', 'Serbian'),
  'az': LanguageName('Azərbaycan', 'Azerbaijani'),
  'sl': LanguageName('Slovenščina', 'Slovenian'),
  'kn': LanguageName('ಕನ್ನಡ', 'Kannada'),
  'et': LanguageName('Eesti', 'Estonian'),
  'mk': LanguageName('Македонски', 'Macedonian'),
  'br': LanguageName('Brezhoneg', 'Breton'),
  'eu': LanguageName('Euskara', 'Basque'),
  'is': LanguageName('Íslenska', 'Icelandic'),
  'hy': LanguageName('Հայերեն', 'Armenian'),
  'ne': LanguageName('नेपाली', 'Nepali'),
  'mn': LanguageName('Монгол', 'Mongolian'),
  'bs': LanguageName('Bosanski', 'Bosnian'),
  'kk': LanguageName('Қазақша', 'Kazakh'),
  'sq': LanguageName('Shqip', 'Albanian'),
  'sw': LanguageName('Kiswahili', 'Swahili'),
  'gl': LanguageName('Galego', 'Galician'),
  'mr': LanguageName('मराठी', 'Marathi'),
  'pa': LanguageName('ਪੰਜਾਬੀ', 'Punjabi'),
  'si': LanguageName('සිංහල', 'Sinhala'),
  'km': LanguageName('ខ្មែរ', 'Khmer'),
  'sn': LanguageName('chiShona', 'Shona'),
  'yo': LanguageName('Yorùbá', 'Yoruba'),
  'so': LanguageName('Soomaali', 'Somali'),
  'af': LanguageName('Afrikaans', 'Afrikaans'),
  'oc': LanguageName('Occitan', 'Occitan'),
  'ka': LanguageName('ქართული', 'Georgian'),
  'be': LanguageName('Беларуская', 'Belarusian'),
  'tg': LanguageName('Тоҷикӣ', 'Tajik'),
  'sd': LanguageName('سنڌي', 'Sindhi'),
  'gu': LanguageName('ગુજરાતી', 'Gujarati'),
  'am': LanguageName('አማርኛ', 'Amharic'),
  'yi': LanguageName('ייִדיש', 'Yiddish'),
  'lo': LanguageName('ລາວ', 'Lao'),
  'uz': LanguageName('Oʻzbekcha', 'Uzbek'),
  'fo': LanguageName('Føroyskt', 'Faroese'),
  'ht': LanguageName('Kreyòl ayisyen', 'Haitian Creole'),
  'ps': LanguageName('پښتو', 'Pashto'),
  'tk': LanguageName('Türkmençe', 'Turkmen'),
  'nn': LanguageName('Nynorsk', 'Nynorsk'),
  'mt': LanguageName('Malti', 'Maltese'),
  'sa': LanguageName('संस्कृतम्', 'Sanskrit'),
  'lb': LanguageName('Lëtzebuergesch', 'Luxembourgish'),
  'my': LanguageName('မြန်မာ', 'Burmese'),
  'bo': LanguageName('བོད་སྐད', 'Tibetan'),
  'tl': LanguageName('Tagalog', 'Tagalog'),
  'mg': LanguageName('Malagasy', 'Malagasy'),
  'as': LanguageName('অসমীয়া', 'Assamese'),
  'tt': LanguageName('Татарча', 'Tatar'),
  'haw': LanguageName('ʻŌlelo Hawaiʻi', 'Hawaiian'),
  'ln': LanguageName('Lingála', 'Lingala'),
  'ha': LanguageName('Hausa', 'Hausa'),
  'ba': LanguageName('Башҡортса', 'Bashkir'),
  'jw': LanguageName('Basa Jawa', 'Javanese'),
  'su': LanguageName('Basa Sunda', 'Sundanese'),
  'yue': LanguageName('粵語', 'Cantonese'),
};

/// A language as the picker lists it.
@immutable
class Language {
  const Language(this.code, this.native, this.english);

  final String code;
  final String native;
  final String english;

  /// Every language Whisper-family models know.
  static Iterable<String> get whisperCodes => _names.keys;

  bool get isAuto => code == autoLanguageCode;

  /// "Deutsch · German", or just the name when both are the same.
  String get label =>
      isAuto || native == english ? native : '$native · $english';

  static Language of(String code) {
    if (code == autoLanguageCode) {
      return const Language(
        autoLanguageCode,
        'Detect automatically',
        'Detect automatically',
      );
    }
    final n = _names[code];
    return n == null
        ? Language(code, code, code)
        : Language(code, n.native, n.english);
  }

  /// English first, "Detect automatically" last, the rest by English name.
  static List<Language> sorted(Iterable<String> codes) {
    final all = {for (final c in codes) c}.map(of).toList();
    int rank(Language l) => l.isAuto ? 2 : (l.code == 'en' ? 0 : 1);
    all.sort((a, b) {
      final r = rank(a).compareTo(rank(b));
      return r != 0 ? r : a.english.compareTo(b.english);
    });
    return all;
  }
}
