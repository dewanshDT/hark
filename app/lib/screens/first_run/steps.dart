import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../app/sections.dart';
import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../data/toast.dart';
import '../permission_rows.dart';
import '../../data/shortcut.dart';
import '../../ui/ui.dart';
import '../cleanup_check.dart';
import '../fn_key_row.dart';
import '../language_select.dart';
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
    return switch (step) {
      WelcomeStep.welcome => WelcomeFrame(
        step: step,
        child: const _WelcomeBody(),
      ),
      WelcomeStep.language => WelcomeFrame(
        step: step,
        onContinue: () async {
          final language = ref.read(settingsProvider).value?.language ?? 'en';
          await ref.read(languageActionsProvider).choose(language, pick: true);
          await ref.read(speechModelProvider.notifier).begin();
        },
        child: const _LanguageBody(),
      ),
      WelcomeStep.permissions => WelcomeFrame(
        step: step,
        canContinue:
            mic == PermissionStatus.granted &&
            permissions?[HarkPermission.overlay] == PermissionStatus.granted &&
            ax == PermissionStatus.granted,
        skipLabel: "Skip, I'll copy and paste",
        child: const _PermissionsBody(),
      ),
      WelcomeStep.microphone => WelcomeFrame(
        step: step,
        canContinue: mic == PermissionStatus.granted,
        child: _MicrophoneBody(status: mic),
      ),
      WelcomeStep.accessibility => WelcomeFrame(
        step: step,
        canContinue: ax == PermissionStatus.granted,
        skipLabel: "Skip, I'll paste myself",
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

class _PermissionsBody extends StatelessWidget {
  const _PermissionsBody();

  @override
  Widget build(BuildContext context) => _steps(const [
    _Body(
      'Keep the keyboard you already use. Hark adds a small bubble on top of it.',
    ),
    HarkPermissionRow(HarkPermission.microphone),
    HarkPermissionRow(HarkPermission.overlay),
    HarkPermissionRow(HarkPermission.accessibility),
    _Body(
      "Android shows a strong warning for Accessibility. Hark uses it only to insert your words. It doesn't read or send what's on screen, and everything stays on this phone.",
    ),
  ]);
}

class _LanguageBody extends ConsumerWidget {
  const _LanguageBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final language = ref.watch(settingsProvider).value?.language ?? 'en';
    return _steps([
      const _Body(
        'Hark turns speech into text on this computer, and each language has its own best model. You can change this later in Settings.',
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: LanguageSelect(
          value: language,
          onChanged: (code) =>
              ref.read(languageActionsProvider).choose(code, pick: true),
        ),
      ),
      LanguageModelNote(language: language),
    ]);
  }
}

class _WelcomeBody extends ConsumerWidget {
  const _WelcomeBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final s = ref.watch(settingsProvider).value;
    final hold = s?.startMode != StartMode.toggle;
    final platform = ref.watch(platformCapabilitiesProvider);
    final caps = shortcutCaps(
      s?.shortcut ?? platform.defaultShortcut,
      windows: platform.windows,
    );
    return _steps([
      if (platform.android)
        Text(
          'Tap the bubble over your keyboard, say what you want to write, and let go.',
          style: HarkType.large.copyWith(color: c.text),
        )
      else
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
      _Body(
        platform.say(
          'Your words show up as captions, get tidied, and land wherever you were typing. Everything runs on this Mac. Nothing is uploaded.',
        ),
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
      _Body(
        platform.android
            ? "Setup takes about a minute. We'll ask for three permissions (microphone, showing over other apps, and Accessibility) and say why for each."
            : platform.windows
            ? "Setup takes about a minute. We'll check the microphone, get the speech model, and let you try it."
            : "Setup takes about a minute. We'll ask for two permissions (microphone and Accessibility) and say why for each.",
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
    final platform = ref.watch(platformCapabilitiesProvider);
    final state = _permissionState(status);
    final denied = state == PermissionState.denied;
    return _steps([
      _Body(
        platform.windows
            ? "The microphone is used only while you hold the shortcut. Windows shows a microphone icon in the ${platform.trayName} whenever it's on."
            : "The microphone is used only while you hold the shortcut. A red dot in the ${platform.trayName} shows whenever it's on.",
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
                  'Microphone access is off. Turn it on in ${platform.systemSettings}, and this screen will notice.',
                PermissionState.needed =>
                  platform.windows
                      ? 'Windows has not been asked yet.'
                      : 'macOS will show its own prompt. Choose Allow.',
              },
        state: state,
        actionLabel: denied
            ? 'Open ${platform.windows ? 'Windows Settings' : 'System Settings'}'
            : 'Allow microphone',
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
        "Hark needs Accessibility to notice your shortcut in every app and to type your words into the one you're using. Hark doesn't read your screen or other windows.",
      ),
      PermissionRow(
        icon: HarkIcons.keyboard,
        title: 'Accessibility',
        disabled: !reachable,
        description: !reachable
            ? "Hark isn't running."
            : state == PermissionState.granted
            ? 'Allowed.'
            : "Not allowed yet. Hark can't hear your shortcut until you allow it.",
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
        const _Body(
          "Prefer not to? Skip it and Hark copies your words to the clipboard for you to paste. Settings and the menu will keep reminding you.",
        ),
      ],
    ]);
  }
}

class _StartModeBody extends ConsumerWidget {
  const _StartModeBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    final platform = ref.watch(platformCapabilitiesProvider);
    final usesFn = !platform.windows && (s?.shortcut.contains('fn') ?? true);
    final label = shortcutLabel(
      s?.shortcut ?? platform.defaultShortcut,
      windows: platform.windows,
    );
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
      if (usesFn) const FnKeyRow(),
    ]);
  }
}

class _CleanupBody extends ConsumerWidget {
  const _CleanupBody();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    final platform = ref.watch(platformCapabilitiesProvider);
    return _steps([
      _Body(
        platform.say(
          'A small language model on this Mac removes "um"s, fixes punctuation, and applies corrections like "Tuesday, no, Wednesday". What you actually said is always kept, one click away.',
        ),
      ),
      BeforeAfter(said: cleanupExample.said, wrote: cleanupExample.wrote),
      SettingGroup(
        children: [
          SettingRow(
            title: 'Clean up my text',
            description: platform.say(
              'Downloads a 2.4 GB model once. Hark checks it is fast enough on this Mac before turning it on, and unloads it when you are not talking.',
            ),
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
  final _field = TextEditingController();

  @override
  void initState() {
    super.initState();
    _field.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _field.dispose();
    super.dispose();
  }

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
    final platform = ref.watch(platformCapabilitiesProvider);
    final caps = shortcutCaps(
      s?.shortcut ?? platform.defaultShortcut,
      windows: platform.windows,
    );
    final listening = agent?.phase == AgentPhase.listening;
    final working = agent?.phase == AgentPhase.working;
    final done =
        _inserted != null || (platform.android && _field.text.isNotEmpty);
    final model = ref.watch(speechModelProvider);
    final ax = ref
        .watch(permissionsProvider)
        .value?[HarkPermission.accessibility];
    final reachable = ref.watch(agentReachableProvider);
    final hotkeyBlind =
        !platform.android &&
        !platform.windows &&
        reachable &&
        (agent?.hotkeyOk == false || ax == PermissionStatus.denied);
    return _steps([
      if (platform.android)
        Text(
          'Tap the box below, then tap the bubble over your keyboard and say a sentence. Or tap Try it here.',
          style: HarkType.body.copyWith(color: c.muted),
        )
      else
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
              "Hark can't see your shortcut yet. Allow Accessibility, then try again.",
          actions: [
            HarkButton(
              label: 'Open Accessibility',
              variant: HarkButtonVariant.primary,
              onPressed: () => ref
                  .read(permissionsProvider.notifier)
                  .openPane(HarkPermission.accessibility),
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
                app: _inserted?.app ?? "",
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
      HarkTextField(
        controller: _field,
        hint: 'Your words land here',
        semanticLabel: 'Try dictating here',
      ),
      if (platform.android)
        Align(
          alignment: Alignment.centerLeft,
          child: HarkButton(
            label: 'Try it',
            variant: HarkButtonVariant.primary,
            onPressed: model.ready
                ? () async {
                    try {
                      await ref.read(harkServiceProvider).testDictation();
                    } catch (e) {
                      ref
                          .read(toastProvider.notifier)
                          .show(
                            'Couldn\'t start: ${e is PlatformException ? e.message : e}',
                          );
                    }
                  }
                : null,
          ),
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
      if (!platform.android)
        Row(
          spacing: 14,
          children: [
            MenuBarHint(taskbar: platform.windows),
            Expanded(
              child: Text(
                'Hark lives in the ${platform.trayName}. Closing this window keeps it running.',
                style: HarkType.body.copyWith(color: c.muted),
              ),
            ),
          ],
        ),
    ]);
  }
}
