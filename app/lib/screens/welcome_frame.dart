import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../app/agent_chrome.dart';
import '../app/sections.dart';
import '../data/platform.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// Frame for the first-run steps: content, step dots, the speech model
/// download in the footer, and Back / skip / Continue. Moving between steps
/// is saved in config, so closing the window resumes where you were.
class WelcomeFrame extends ConsumerWidget {
  const WelcomeFrame({
    super.key,
    required this.step,
    this.child,
    this.canContinue = true,
    this.skipLabel,
    this.onContinue,
  });

  final WelcomeStep step;
  final Widget? child;
  final bool canContinue;

  /// A secondary way past a step that needs something from the user.
  final String? skipLabel;

  /// Runs, and is awaited, before Continue moves on.
  final Future<void> Function()? onContinue;

  Future<void> _next(WidgetRef ref, BuildContext context, int index) async {
    await onContinue?.call();
    if (context.mounted) await _move(ref, context, index + 1);
  }

  Future<void> _move(WidgetRef ref, BuildContext context, int to) async {
    final steps = WelcomeStep.of(ref.read(platformCapabilitiesProvider));
    final settings = ref.read(settingsProvider.notifier);
    await ref.read(settingsProvider.future);
    await settings.change((s) => s.copyWith(firstRunStep: to));
    if (context.mounted) context.go(steps[to].path);
  }

  Future<void> _finish(WidgetRef ref, BuildContext context) async {
    await ref.read(settingsProvider.future);
    await ref
        .read(settingsProvider.notifier)
        .change((s) => s.copyWith(firstRunDone: true, firstRunStep: 0));
    if (context.mounted) {
      context.go(entryPath(ref.read(platformCapabilitiesProvider)));
    }
  }

  Widget _compact(
    BuildContext context,
    WidgetRef ref,
    HarkColors c,
    int index,
    int count,
    bool last,
    bool canGo,
    SpeechModelStatus model,
  ) {
    final caps = ref.read(platformCapabilitiesProvider);
    return Scaffold(
      backgroundColor: c.surface,
      body: SafeArea(
        child: AgentChrome(
          child: Column(
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 20, 20, 0),
                child: StepBars(count: count, current: index),
              ),
              Expanded(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.fromLTRB(20, 18, 20, 16),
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
                      const SizedBox(height: 16),
                      child ?? const SizedBox.shrink(),
                    ],
                  ),
                ),
              ),
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 8,
                  children: [
                    const SpeechModelFooter(),
                    HarkButton(
                      label: last ? 'Done' : 'Continue',
                      variant: HarkButtonVariant.primary,
                      onPressed: canGo
                          ? () => last
                                ? _finish(ref, context)
                                : _next(ref, context, index)
                          : null,
                    ),
                    if (skipLabel != null && !canContinue)
                      HarkButton(
                        label: skipLabel!,
                        variant: HarkButtonVariant.ghost,
                        onPressed: () => _move(ref, context, index + 1),
                      ),
                    if (last &&
                        model.phase == SpeechModelPhase.failed &&
                        canContinue)
                      HarkButton(
                        label: 'Finish anyway',
                        variant: HarkButtonVariant.ghost,
                        onPressed: () => _finish(ref, context),
                      ),
                    if (index > 0)
                      HarkButton(
                        label: 'Back',
                        variant: HarkButtonVariant.ghost,
                        onPressed: () => _move(ref, context, index - 1),
                      )
                    else
                      HarkButton(
                        label: 'Set up later',
                        variant: HarkButtonVariant.ghost,
                        onPressed: () => context.go(entryPath(caps)),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final caps = ref.watch(platformCapabilitiesProvider);
    final steps = WelcomeStep.of(caps);
    final index = steps.indexOf(step);
    final last = index == steps.length - 1;
    final model = ref.watch(speechModelProvider);
    final modelBlocks = last && !model.ready;
    final canGo = canContinue && !modelBlocks;
    if (caps.compact) {
      return _compact(context, ref, c, index, steps.length, last, canGo, model);
    }
    return Scaffold(
      backgroundColor: c.surface,
      body: Column(
        children: [
          SizedBox(
            height: defaultTargetPlatform == TargetPlatform.macOS ? 40 : 16,
          ),
          Expanded(
            child: AgentChrome(
              child: Column(
                children: [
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
                    padding: const EdgeInsets.symmetric(
                      horizontal: 32,
                      vertical: 16,
                    ),
                    decoration: BoxDecoration(
                      border: Border(top: BorderSide(color: c.line)),
                    ),
                    child: Row(
                      children: [
                        StepDots(count: steps.length, current: index),
                        const SizedBox(width: 24),
                        const Expanded(child: SpeechModelFooter()),
                        if (index == 0)
                          HarkButton(
                            label: 'Set up later',
                            variant: HarkButtonVariant.ghost,
                            onPressed: () => context.go(entryPath(caps)),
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
                        if (last &&
                            model.phase == SpeechModelPhase.failed &&
                            canContinue)
                          HarkButton(
                            label: 'Finish anyway',
                            variant: HarkButtonVariant.ghost,
                            onPressed: () => _finish(ref, context),
                          ),
                        const SizedBox(width: 8),
                        HarkButton(
                          label: last ? 'Done' : 'Continue',
                          variant: HarkButtonVariant.primary,
                          onPressed: canGo
                              ? () => last
                                    ? _finish(ref, context)
                                    : _next(ref, context, index)
                              : null,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Speech model download status, with Retry when it fails. Reading the model provider is what
/// starts the download, so it begins on whichever step the app opens at.
class SpeechModelFooter extends ConsumerWidget {
  const SpeechModelFooter({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final m = ref.watch(speechModelProvider);
    final style = HarkType.tabularOf(HarkType.small).copyWith(color: c.muted);
    final downloading = m.phase == SpeechModelPhase.downloading;
    final String text = switch (m.phase) {
      SpeechModelPhase.downloading =>
        'Downloading speech model · ${(m.fraction * 100).round()}%',
      SpeechModelPhase.ready => 'Speech model ready',
      SpeechModelPhase.waiting =>
        'The speech model downloads after you pick a language',
      SpeechModelPhase.preparing => 'Preparing the speech model…',
      SpeechModelPhase.failed => '',
    };
    return Align(
      alignment: Alignment.centerLeft,
      child: m.phase == SpeechModelPhase.failed
          ? InlineError(
              message: "Couldn't download the speech model: ${m.error}",
              onRetry: () => ref.read(speechModelProvider.notifier).retry(),
            )
          : Semantics(
              liveRegion: true,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (downloading)
                    SizedBox(
                      width: 96,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(2),
                        child: LinearProgressIndicator(
                          value: m.fraction,
                          minHeight: 4,
                          color: c.focus,
                          backgroundColor: c.line,
                        ),
                      ),
                    ),
                  if (downloading) const SizedBox(width: 10),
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
