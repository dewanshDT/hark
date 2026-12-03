import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../app/sections.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// Frame for the six first-run steps: content, step dots, the speech model
/// download in the footer, and Back / skip / Continue. Moving between steps
/// is saved in config, so closing the window resumes where you were.
class WelcomeFrame extends ConsumerWidget {
  const WelcomeFrame({
    super.key,
    required this.step,
    this.child,
    this.canContinue = true,
    this.skipLabel,
  });

  final WelcomeStep step;
  final Widget? child;
  final bool canContinue;

  /// A secondary way past a step that needs something from the user.
  final String? skipLabel;

  Future<void> _move(WidgetRef ref, BuildContext context, int to) async {
    final settings = ref.read(settingsProvider.notifier);
    await ref.read(settingsProvider.future);
    await settings.change((s) => s.copyWith(firstRunStep: to));
    if (context.mounted) context.go(WelcomeStep.values[to].path);
  }

  Future<void> _finish(WidgetRef ref, BuildContext context) async {
    await ref.read(settingsProvider.future);
    await ref
        .read(settingsProvider.notifier)
        .change((s) => s.copyWith(firstRunDone: true, firstRunStep: 0));
    if (context.mounted) context.go(SettingsSection.general.path);
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final index = step.index;
    final last = index == WelcomeStep.values.length - 1;
    return Scaffold(
      backgroundColor: c.surface,
      body: Column(
        children: [
          SizedBox(
            height: defaultTargetPlatform == TargetPlatform.macOS ? 40 : 16,
          ),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(64, 24, 64, 24),
              child: Align(
                alignment: Alignment.topLeft,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 640),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: Text(
                          step.title,
                          style: HarkType.title.copyWith(color: c.text),
                        ),
                      ),
                      const SizedBox(height: 20),
                      child ?? const SizedBox.shrink(),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 16),
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: c.line)),
            ),
            child: Row(
              children: [
                StepDots(count: WelcomeStep.values.length, current: index),
                const SizedBox(width: 24),
                const Expanded(child: SpeechModelFooter()),
                if (index == 0)
                  HarkButton(
                    label: 'Set up later',
                    variant: HarkButtonVariant.ghost,
                    onPressed: () => context.go(SettingsSection.general.path),
                  ),
                if (index > 0)
                  HarkButton(
                    label: 'Back',
                    variant: HarkButtonVariant.ghost,
                    onPressed: () => _move(ref, context, index - 1),
                  ),
                if (skipLabel != null && !canContinue)
                  HarkButton(
                    label: skipLabel!,
                    variant: HarkButtonVariant.ghost,
                    onPressed: () => _move(ref, context, index + 1),
                  ),
                const SizedBox(width: 8),
                HarkButton(
                  label: last ? 'Finish' : 'Continue',
                  variant: HarkButtonVariant.primary,
                  onPressed: canContinue
                      ? () => last
                            ? _finish(ref, context)
                            : _move(ref, context, index + 1)
                      : null,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// Speech model download status. Reading the bootstrap provider is what
/// starts the download, so it begins on whichever step the app opens at.
class SpeechModelFooter extends ConsumerWidget {
  const SpeechModelFooter({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final boot = ref.watch(speechBootstrapProvider);
    final p = ref.watch(downloadProgressProvider).value;
    final style = HarkType.tabularOf(HarkType.small).copyWith(color: c.muted);
    final String text;
    if (p != null && !p.done) {
      text = 'Downloading speech model · ${(p.fraction * 100).round()}%';
    } else if (p?.done == true || boot.value == true) {
      text = 'Speech model ready';
    } else {
      text = 'Preparing the speech model…';
    }
    return Align(
      alignment: Alignment.centerLeft,
      child: Semantics(
        liveRegion: true,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (p != null && !p.done)
              SizedBox(
                width: 96,
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(2),
                  child: LinearProgressIndicator(
                    value: p.fraction,
                    minHeight: 4,
                    color: c.focus,
                    backgroundColor: c.line,
                  ),
                ),
              ),
            if (p != null && !p.done) const SizedBox(width: 10),
            Flexible(
              child: Text(
                text,
                style: style,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
