import '../data/platform.dart';
import '../ui/ui.dart';

/// D34 order. History keeps its own route but sits in the sidebar between
/// Vocabulary and Memory, as in the approved design.
enum SettingsSection {
  general('General', HarkIcons.waveform, '/settings/general'),
  captions('Captions', HarkIcons.captions, '/settings/captions'),
  speechModel('Speech model', HarkIcons.model, '/settings/speech-model'),
  cleanup('Clean-up', HarkIcons.cleanup, '/settings/clean-up'),
  vocabulary('Vocabulary', HarkIcons.vocabulary, '/settings/vocabulary'),
  history('History', HarkIcons.history, '/history'),
  memory('Memory and storage', HarkIcons.memory, '/settings/memory'),
  about('About', HarkIcons.info, '/settings/about');

  const SettingsSection(this.label, this.icon, this.path);
  final String label;
  final HarkIcons icon;
  final String path;

  static SettingsSection? fromLocation(String location) {
    for (final s in values) {
      if (location == s.path || location.startsWith('${s.path}/')) return s;
    }
    return null;
  }

  static SettingsSection? fromSlug(String slug) {
    for (final s in values) {
      if (s != history && s.path == '/settings/$slug') return s;
    }
    return null;
  }
}

/// The phone's home list; the Mac opens on General instead.
const homePath = '/home';

/// Where the app lands once first run is done.
String entryPath(PlatformCapabilities caps) =>
    caps.compact ? homePath : SettingsSection.general.path;

/// The sections the phone's home lists: all of them, in D34 order.
const phoneSections = SettingsSection.values;

enum WelcomeStep {
  welcome('welcome', 'Talk anywhere. Hark writes it down.'),
  language('language', 'What language do you speak?'),
  permissions('permissions', 'Let Hark work over any keyboard'),
  microphone('microphone', 'Let Hark hear you'),
  accessibility('accessibility', 'Let Hark type for you'),
  startMode('start-mode', 'How do you want to start?'),
  cleanup('clean-up', 'Tidy what you say'),
  tryIt('try-it', 'Try it');

  const WelcomeStep(this.slug, this.title);
  final String slug;
  final String title;

  String get path => '/welcome/$slug';

  static WelcomeStep? fromSlug(String slug) {
    for (final s in values) {
      if (s.slug == slug) return s;
    }
    return null;
  }

  /// The steps this platform walks through: seven on the Mac, six on Windows (no Accessibility
  /// grant), five on the phone.
  static List<WelcomeStep> of(PlatformCapabilities caps) => caps.compact
      ? const [welcome, language, permissions, cleanup, tryIt]
      : caps.windows
      ? const [welcome, language, microphone, startMode, cleanup, tryIt]
      : const [
          welcome,
          language,
          microphone,
          accessibility,
          startMode,
          cleanup,
          tryIt,
        ];
}
