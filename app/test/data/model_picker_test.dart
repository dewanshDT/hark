import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/languages.dart';
import 'package:hark_settings/data/model_picker.dart';
import 'package:hark_settings/data/models.dart';

ModelInfo _m(
  String id, {
  List<String> languages = const ['en'],
  ModelTier tier = ModelTier.option,
  ModelStatus status = ModelStatus.notDownloaded,
  bool auto = false,
  String? unavailable,
  int disk = 0,
  int memory = 0,
  String? license,
}) => ModelInfo(
  id: id,
  kind: ModelKind.speech,
  name: id,
  description: '',
  status: status,
  languages: languages,
  autoLanguage: auto,
  tier: tier,
  unavailable: unavailable,
  diskMb: disk,
  memoryMb: memory,
  license: license,
);

void main() {
  final models = [
    _m('tiny'),
    _m('parakeet', tier: ModelTier.recommended),
    _m('v3', languages: ['en', 'de'], tier: ModelTier.recommended),
    _m('turbo', languages: ['*'], auto: true, tier: ModelTier.recommended),
    _m('odd', languages: ['*'], tier: ModelTier.experimental),
    _m('sense', languages: ['zh', 'ja']),
  ];

  group('groupModels', () {
    test('filters by language and splits by tier, best first', () {
      final g = groupModels(models, 'de', ['v3', 'turbo']);
      expect(g.recommended.map((m) => m.id), ['v3', 'turbo']);
      expect(g.other, isEmpty);
      expect(g.experimental.map((m) => m.id), ['odd']);
    });

    test('flags only the first recommendation', () {
      final g = groupModels(models, 'en', ['parakeet', 'v3']);
      expect(g.recommended.map((m) => (m.id, m.recommended)), [
        ('parakeet', true),
        ('v3', false),
        ('turbo', false),
      ]);
      expect(g.other.map((m) => m.id), ['tiny']);
    });

    test('auto keeps models that detect the language', () {
      final g = groupModels(models, autoLanguageCode, ['turbo']);
      expect([...g.recommended, ...g.other].map((m) => m.id), ['turbo']);
    });

    test('a language every model struggles with is all experimental', () {
      final g = groupModels(models, 'hi', ['turbo'], experimental: true);
      expect(g.recommended, isEmpty);
      expect(g.experimental.map((m) => m.id), ['turbo', 'odd']);
    });

    test('the heading names the language', () {
      expect(recommendedHeading('de'), 'Recommended for German');
      expect(recommendedHeading('auto'), 'Recommended for automatic detection');
    });
  });

  group('planLanguageChange', () {
    LanguageChange plan(
      List<ModelInfo> ms,
      List<String> ranking,
      String current,
      String lang,
    ) => planLanguageChange(
      models: ms,
      ranking: ranking,
      currentId: current,
      language: lang,
    );

    test('keeps a current model that handles the language', () {
      final r = plan(models, ['v3'], 'v3', 'de');
      expect(r.outcome, LanguageOutcome.kept);
    });

    test('switches to the best installed model', () {
      final ms = [
        _m('tiny', status: ModelStatus.ready),
        _m('v3', languages: ['en', 'de']),
        _m('turbo', languages: ['*'], status: ModelStatus.ready),
      ];
      final r = plan(ms, ['v3', 'turbo'], 'tiny', 'de');
      expect(r.outcome, LanguageOutcome.switched);
      expect(r.modelId, 'turbo');
    });

    test('offers the top recommendation when nothing installed fits', () {
      final ms = [
        _m('tiny', status: ModelStatus.ready),
        _m('v3', languages: ['de']),
      ];
      final r = plan(ms, ['v3'], 'tiny', 'de');
      expect(r.outcome, LanguageOutcome.needsDownload);
      expect(r.modelId, 'v3');
    });

    test('never picks a model this machine cannot run', () {
      final ms = [
        _m('tiny', status: ModelStatus.ready),
        _m('big', languages: ['de'], unavailable: 'No'),
        _m('v3', languages: ['de']),
      ];
      final r = plan(ms, ['big', 'v3'], 'tiny', 'de');
      expect(r.modelId, 'v3');
    });
  });

  test('modelDetails lists download, memory and licence', () {
    expect(
      modelDetails(_m('a', disk: 1621, memory: 3500, license: 'CC-BY-4.0')),
      '1.6 GB download · 3.5 GB of memory · CC-BY-4.0',
    );
    expect(
      modelDetails(_m('b', disk: 106, memory: 450)),
      '106 MB download · 450 MB of memory',
    );
  });

  group('Language', () {
    test('names in their own language and English', () {
      expect(Language.of('de').label, 'Deutsch · German');
      expect(Language.of('en').label, 'English');
      expect(Language.of('xx').label, 'xx');
      expect(Language.of('auto').label, 'Detect automatically');
    });

    test('sorts English first, automatic last', () {
      final l = Language.sorted(['zh', 'auto', 'de', 'en']);
      expect(l.map((e) => e.code), ['en', 'zh', 'de', 'auto']);
    });
  });
}
