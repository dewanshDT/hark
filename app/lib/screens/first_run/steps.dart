import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../app/sections.dart';
import '../../data/models.dart';
import '../../data/providers.dart';
import '../../data/shortcut.dart';
import '../../ui/ui.dart';
import '../cleanup_check.dart';
import '../permission_rows.dart';
import '../settings/models.dart';
import '../welcome_frame.dart';

class _Body extends StatelessWidget {
  const _Body(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Text(
    text,
    style: HarkType.body.copyWith(color: HarkColors.of(context).muted),
  );
}

Widget _steps(List<Widget> children) => Column(
  crossAxisAlignment: CrossAxisAlignment.stretch,
  spacing: 16,
  children: children,
);

PermissionState _permissionState(PermissionStatus? s) => switch (s) {
  PermissionStatus.granted => PermissionState.granted,
  PermissionStatus.denied => PermissionState.denied,
  _ => PermissionState.needed,
};

/// The body for one first-run step, inside the shared frame.
class FirstRunStep extends ConsumerWidget {
  const FirstRunStep({super.key, required this.step});

  final WelcomeStep step;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final permissions = ref.watch(permissionsProvider).value;
    final mic = permissions?[HarkPermission.microphone];
    final ax = permissions?[HarkPermission.accessibility];
    final im = permissions?[HarkPermission.inputMonitoring];
    final imOk = im == PermissionStatus.granted;
    return switch (step) {
      WelcomeStep.welcome => WelcomeFrame(
        step: step,
        child: const _WelcomeBody(),
      ),
      WelcomeStep.microphone => WelcomeFrame(
        step: step,
        canContinue: mic == PermissionStatus.granted,
        child: _MicrophoneBody(status: mic),
      ),
      WelcomeStep.accessibility => WelcomeFrame(
        step: step,
        canContinue: ax == PermissionStatus.granted && imOk,
        skipLabel: imOk ? "I'll paste myself" : null,
        child: _AccessibilityBody(status: ax),
      ),
      WelcomeStep.startMode => WelcomeFrame(
        step: step,
        child: const _StartModeBody(),
      ),
      WelcomeStep.cleanup => WelcomeFrame(
        step: step,
        child: const _CleanupBody(),
      ),
      WelcomeStep.tryIt => WelcomeFrame(step: step, child: const _TryItBody()),
    };
  }
}

class _WelcomeBody extends ConsumerWidget {
  const _WelcomeBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final s = ref.watch(settingsProvider).value;
    final hold = s?.startMode != StartMode.toggle;
    final caps = shortcutCaps(s?.shortcut ?? const ['fn']);
    return _steps([
      Wrap(
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 6,
        children: [
          Text(
            hold ? 'Hold' : 'Tap',
            style: HarkType.large.copyWith(color: c.text),
          ),
          Keycaps(caps),
          Text(
            ', say what you want to write, and let go.',
            style: HarkType.large.copyWith(color: c.text),
          ),
        ],
      ),
      const _Body(
        'Your words show up as captions, get tidied, and land wherever you were typing. Everything runs on this Mac. Nothing is uploaded.',
      ),
      Container(
        padding: const EdgeInsets.all(20),
        decoration: BoxDecoration(
          color: c.stage,
          borderRadius: BorderRadius.circular(12),
        ),
        alignment: Alignment.center,
        child: const CaptionBand(
          text: 'Can you send the report by Friday? Thanks.',
          size: 18,
          settling: 0,
        ),
      ),
      const _Body(
        "Setup takes about a minute. We'll ask for three permissions (microphone, Accessibility and Input Monitoring) and say why for each.",
      ),
    ]);
  }
}

class _MicrophoneBody extends ConsumerWidget {
  const _MicrophoneBody({required this.status});

  final PermissionStatus? status;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final ctl = ref.read(permissionsProvider.notifier);
    final reachable = ref.watch(agentReachableProvider);
    final state = _permissionState(status);
    final denied = state == PermissionState.denied;
    return _steps([
      const _Body(
        "The microphone is used only while you hold the shortcut. A red dot in the menu bar shows whenever it's on.",
      ),
      PermissionRow(
        icon: HarkIcons.mic,
        title: 'Microphone',
        disabled: !reachable,
        description: !reachable
            ? "Hark isn't running."
            : switch (state) {
                PermissionState.granted => 'Allowed.',
                PermissionState.denied =>
                  'Microphone access is off. Turn it on in System Settings, and this screen will notice.',
                PermissionState.needed =>
                  'macOS will show its own prompt. Choose Allow.',
              },
        state: state,
        actionLabel: denied ? 'Open System Settings' : 'Allow microphone',
        onAction: () => denied
            ? ctl.openPane(HarkPermission.microphone)
            : ctl.request(HarkPermission.microphone),
      ),
    ]);
  }
}

class _AccessibilityBody extends ConsumerWidget {
  const _AccessibilityBody({required this.status});

  final PermissionStatus? status;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final ctl = ref.read(permissionsProvider.notifier);
    final reachable = ref.watch(agentReachableProvider);
    final state = _permissionState(status);
    Widget numbered(int n, String text) => Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          width: 24,
          child: Text(
            '$n',
            style: HarkType.tabularOf(HarkType.body).copyWith(color: c.muted),
          ),
        ),
        Expanded(
          child: Text(text, style: HarkType.body.copyWith(color: c.text)),
        ),
      ],
    );
    return _steps([
      const _Body(
        "To put your words into the app you're using, macOS needs to let Hark type. Hark doesn't read your screen or other windows.",
      ),
      PermissionRow(
        icon: HarkIcons.keyboard,
        title: 'Accessibility',
        disabled: !reachable,
        description: !reachable
            ? "Hark isn't running."
            : state == PermissionState.granted
            ? 'Allowed.'
            : 'Not allowed yet. You can skip this and paste the text yourself.',
        state: state,
        actionLabel: 'Open System Settings',
        onAction: () => ctl.openPane(HarkPermission.accessibility),
      ),
      if (state != PermissionState.granted) ...[
        numbered(1, 'Settings opens at Privacy & Security › Accessibility.'),
        numbered(2, 'Turn on Hark.'),
        const _Body(
          "This screen notices by itself, so there's no need to come back and click.",
        ),
      ],
      const _Body(
        'Hark also needs Input Monitoring to notice the shortcut key, so this one is required. Turn on Hark under Input Monitoring too.',
      ),
      const HarkPermissionRow(HarkPermission.inputMonitoring),
    ]);
  }
}

class _StartModeBody extends ConsumerWidget {
  const _StartModeBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    final usesFn = s?.shortcut.contains('fn') ?? true;
    final label = shortcutLabel(s?.shortcut ?? const ['fn']);
    return _steps([
      const _Body('You can change this any time in settings.'),
      ChoiceCard(
        title: 'Hold $label',
        badge: 'Recommended',
        description:
            'Hold while you talk, let go to finish. Best for quick messages, like a walkie-talkie.',
        selected: s?.startMode != StartMode.toggle,
        onSelect: () =>
            ctl.change((s) => s.copyWith(startMode: StartMode.hold)),
      ),
      ChoiceCard(
        title: 'Tap $label to start and stop',
        description:
            'Tap once to start, tap again to finish. Hands-free, best for long thoughts.',
        selected: s?.startMode == StartMode.toggle,
        onSelect: () =>
            ctl.change((s) => s.copyWith(startMode: StartMode.toggle)),
      ),
      if (usesFn)
        SettingGroup(
          children: [
            SettingRow(
              title: 'macOS opens the emoji picker when you press fn',
              description:
                  'Set "Press fn key to" to "Do Nothing" in Keyboard settings so fn is yours, or pick another shortcut later in settings.',
              trailing: HarkButton(
                label: 'Open Keyboard Settings',
                onPressed: () =>
                    ref.read(agentRepositoryProvider).openKeyboardSettings(),
              ),
            ),
          ],
        ),
    ]);
  }
}

class _CleanupBody extends ConsumerWidget {
  const _CleanupBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    return _steps([
      const _Body(
        'A small language model on this Mac removes "um"s, fixes punctuation, and applies corrections like "Tuesday, no, Wednesday". What you actually said is always kept, one click away.',
      ),
      BeforeAfter(said: cleanupExample.said, wrote: cleanupExample.wrote),
      SettingGroup(
        children: [
          SettingRow(
            title: 'Clean up my text',
            description:
                'Downloads a 2.4 GB model once. Hark checks it is fast enough on this Mac before turning it on, and unloads it when you are not talking.',
            trailing: HarkSwitch(
              semanticLabel: 'Clean up text',
              value: s?.cleanupEnabled ?? false,
              onChanged: s == null
                  ? null
                  : (v) async {
                      await ctl.change((s) => s.copyWith(cleanupEnabled: v));
                      if (v) {
                        ref
                            .read(
                              cleanupSetupProvider(s.cleanupModelId).notifier,
                            )
                            .start();
                      }
                    },
            ),
          ),
        ],
      ),
      const CleanupCheckPanel(autoEnable: true),
    ]);
  }
}

class _TryItBody extends ConsumerStatefulWidget {
  const _TryItBody();

  @override
  ConsumerState<_TryItBody> createState() => _TryItBodyState();
}

class _TryItBodyState extends ConsumerState<_TryItBody> {
  InsertedEvent? _inserted;

  @override
  Widget build(BuildContext context) {
    ref.listen(agentStateProvider, (_, next) {
      final e = next.value?.inserted;
      if (e != null) setState(() => _inserted = e);
    });
    final c = HarkColors.of(context);
    final s = ref.watch(settingsProvider).value;
    final agent = ref.watch(agentStateProvider).value;
    final hold = s?.startMode != StartMode.toggle;
    final caps = shortcutCaps(s?.shortcut ?? const ['fn']);
    final listening = agent?.phase == AgentPhase.listening;
    final working = agent?.phase == AgentPhase.working;
    final done = _inserted != null;
    final model = ref.watch(speechModelProvider);
    final im = ref
        .watch(permissionsProvider)
        .value?[HarkPermission.inputMonitoring];
    final reachable = ref.watch(agentReachableProvider);
    final hotkeyBlind =
        reachable &&
        (agent?.hotkeyOk == false || im == PermissionStatus.denied);
    return _steps([
      Wrap(
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 6,
        children: [
          Text(
            hold ? 'Hold' : 'Tap',
            style: HarkType.body.copyWith(color: c.muted),
          ),
          Keycaps(caps),
          Text(
            hold
                ? 'and say a sentence, then let go.'
                : 'to start, say a sentence, then tap again.',
            style: HarkType.body.copyWith(color: c.muted),
          ),
        ],
      ),
      if (hotkeyBlind)
        HarkBanner(
          message:
              "Hark can't see your shortcut yet. Allow Input Monitoring, then try again.",
          actions: [
            HarkButton(
              label: 'Open Input Monitoring',
              variant: HarkButtonVariant.primary,
              onPressed: () => ref
                  .read(permissionsProvider.notifier)
                  .openPane(HarkPermission.inputMonitoring),
            ),
          ],
        ),
      Container(
        constraints: const BoxConstraints(minHeight: 150),
        padding: const EdgeInsets.all(20),
        decoration: BoxDecoration(
          color: c.stage,
          borderRadius: BorderRadius.circular(12),
        ),
        alignment: Alignment.center,
        child: listening && agent!.caption.isNotEmpty
            ? Column(
                mainAxisSize: MainAxisSize.min,
                spacing: 10,
                children: [
                  CaptionBand(text: agent.caption, size: 18, lines: 2),
                  CaptionStatus(
                    kind: CaptionStatusKind.listening,
                    keyLabel: caps.join(' '),
                  ),
                ],
              )
            : working
            ? const CaptionStatus(kind: CaptionStatusKind.tidying)
            : done
            ? CaptionStatus(
                kind: CaptionStatusKind.inserted,
                app: _inserted!.app,
              )
            : !model.ready
            ? Text(
                model.phase == SpeechModelPhase.failed
                    ? "The speech model didn't download, so Hark can't hear you yet. Use Retry below."
                    : 'Hark is still getting the speech model. You can try as soon as it is ready.',
                style: HarkType.body.copyWith(color: c.muted),
                textAlign: TextAlign.center,
              )
            : hotkeyBlind
            ? Text(
                "Hark can't see your shortcut yet.",
                style: HarkType.body.copyWith(color: c.muted),
              )
            : Text(
                'Your captions appear here while you talk.',
                style: HarkType.body.copyWith(color: c.muted),
              ),
      ),
      const HarkTextField(
        hint: 'Your words land here',
        semanticLabel: 'Try dictating here',
      ),
      if (done)
        Row(
          children: [
            HarkIcon(HarkIcons.check, size: 16, color: c.done),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                "Inserted. You've got it.",
                style: HarkType.label.copyWith(color: c.text),
              ),
            ),
          ],
        ),
      Row(
        spacing: 14,
        children: [
          const MenuBarHint(),
          Expanded(
            child: Text(
              'Hark lives in the menu bar. Closing this window keeps it running.',
              style: HarkType.body.copyWith(color: c.muted),
            ),
          ),
        ],
      ),
    ]);
  }
}
