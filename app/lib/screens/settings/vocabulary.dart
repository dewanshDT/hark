import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../section_page.dart';

class VocabularySection extends ConsumerStatefulWidget {
  const VocabularySection({super.key});

  @override
  ConsumerState<VocabularySection> createState() => _VocabularySectionState();
}

class _VocabularySectionState extends ConsumerState<VocabularySection> {
  final _word = TextEditingController();
  final _heard = TextEditingController();
  final _meant = TextEditingController();
  bool _adding = false;

  @override
  void dispose() {
    _word.dispose();
    _heard.dispose();
    _meant.dispose();
    super.dispose();
  }

  void _addWord(String w) {
    final word = w.trim();
    if (word.isEmpty) return;
    _word.clear();
    ref
        .read(settingsProvider.notifier)
        .change(
          (s) => s.vocabulary.contains(word)
              ? s
              : s.copyWith(vocabulary: [...s.vocabulary, word]),
        );
  }

  void _addReplacement() {
    final heard = _heard.text.trim();
    final meant = _meant.text.trim();
    if (heard.isEmpty || meant.isEmpty) return;
    _heard.clear();
    _meant.clear();
    setState(() => _adding = false);
    ref
        .read(settingsProvider.notifier)
        .change(
          (s) => s.copyWith(replacements: {...s.replacements, heard: meant}),
        );
  }

  @override
  Widget build(BuildContext context) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    final c = HarkColors.of(context);
    Widget heading(String title, String body) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: HarkType.large.copyWith(color: c.text)),
        const SizedBox(height: 4),
        Text(body, style: HarkType.small.copyWith(color: c.muted)),
        const SizedBox(height: 12),
      ],
    );
    return SectionPage(
      title: 'Vocabulary',
      subtitle:
          'Teach Hark the names and words you use, and fix the ones it keeps getting wrong.',
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            heading(
              'Words to expect',
              'Names, products, jargon. The speech model and clean-up both lean towards these spellings.',
            ),
            HarkTextField(
              controller: _word,
              hint: 'Add a word, e.g. Kubernetes',
              onSubmitted: _addWord,
            ),
            const SizedBox(height: 12),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                for (final w in s.vocabulary)
                  WordChip(
                    label: w,
                    onRemove: () => ctl.change(
                      (s) => s.copyWith(
                        vocabulary: s.vocabulary.where((x) => x != w).toList(),
                      ),
                    ),
                  ),
              ],
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            heading(
              'Always replace',
              'When Hark hears the left side, it writes the right side. Whole words only, any capitalisation.',
            ),
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Text(
                'Tip: in History, select a word in a dictation and choose Always replace a word to add it here.',
                style: HarkType.small.copyWith(color: c.muted),
              ),
            ),
            for (final e in s.replacements.entries)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: ReplaceRow(
                  key: ValueKey(e.key),
                  heard: e.key,
                  meant: e.value,
                  onMeantChanged: (v) => ctl.change(
                    (s) =>
                        s.copyWith(replacements: {...s.replacements, e.key: v}),
                  ),
                  onRemove: () => ctl.change(
                    (s) => s.copyWith(
                      replacements: Map.of(s.replacements)..remove(e.key),
                    ),
                  ),
                ),
              ),
            if (_adding)
              Row(
                children: [
                  Expanded(
                    child: HarkTextField(
                      controller: _heard,
                      hint: 'Hark hears',
                      semanticLabel: 'Hark hears',
                    ),
                  ),
                  SizedBox(
                    width: 28,
                    child: Center(
                      child: Text(
                        '→',
                        style: HarkType.body.copyWith(color: c.muted),
                      ),
                    ),
                  ),
                  Expanded(
                    child: HarkTextField(
                      controller: _meant,
                      hint: 'You meant',
                      semanticLabel: 'You meant',
                      onSubmitted: (_) => _addReplacement(),
                    ),
                  ),
                  const SizedBox(width: 8),
                  HarkButton(label: 'Add', onPressed: _addReplacement),
                ],
              )
            else
              Align(
                alignment: Alignment.centerLeft,
                child: HarkButton(
                  label: 'Add replacement',
                  onPressed: () => setState(() => _adding = true),
                ),
              ),
          ],
        ),
      ],
    );
  }
}
