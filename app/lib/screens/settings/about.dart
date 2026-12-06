import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../section_page.dart';
import 'reveal.dart';

const repoUrl = 'https://github.com/dewanshDT/hark';
const releasesUrl = '$repoUrl/releases/latest';

const signingNotice =
    'Update signing isn\'t set up — updates will ask for permissions again. Run the install command in Terminal to fix it.';

/// "just now", "2 min ago", "3 h ago", "2 days ago".
String timeAgo(DateTime then, DateTime now) {
  final d = now.difference(then);
  if (d.inSeconds < 60) return 'just now';
  if (d.inMinutes < 60) return '${d.inMinutes} min ago';
  if (d.inHours < 24) return '${d.inHours} h ago';
  final days = d.inDays;
  return days == 1 ? 'yesterday' : '$days days ago';
}

String updateHeadline(UpdateStatus u, DateTime now) {
  switch (u.phase) {
    case UpdatePhase.idle:
      return 'Hark checks for updates by itself, or you can check now';
    case UpdatePhase.checking:
      return 'Checking for updates…';
    case UpdatePhase.upToDate:
      final at = u.lastChecked;
      return at == null
          ? 'Hark is up to date'
          : 'Hark is up to date · checked ${timeAgo(at, now)}';
    case UpdatePhase.available:
      return 'Hark ${u.version} is available';
    case UpdatePhase.downloading:
      return 'Downloading Hark ${u.version ?? ''}'.trimRight();
    case UpdatePhase.ready:
      return 'Hark ${u.version} is ready to install';
    case UpdatePhase.installing:
      return 'Updating Hark';
    case UpdatePhase.failed:
      return 'Couldn\'t update Hark';
  }
}

class AboutSection extends ConsumerWidget {
  const AboutSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final caps = ref.watch(platformCapabilitiesProvider);
    final update =
        ref.watch(updateStatusProvider).value ?? const UpdateStatus();
    final settings = ref.watch(settingsProvider).value;
    final settingsVersion = ref.watch(appVersionProvider);
    final paths = ref.watch(aboutPathsProvider).value;
    final reachable = ref.watch(agentReachableProvider);
    final speech = ref.watch(modelsProvider(ModelKind.speech)).value;
    final agent = ref.read(agentRepositoryProvider);
    final system = ref.read(systemRepositoryProvider);
    final now = ref.watch(nowProvider)();
    final signingReady = ref.watch(updateSigningReadyProvider).value ?? true;

    final engine = settings == null
        ? null
        : speech
                  ?.where((m) => m.id == settings.speechModelId)
                  .firstOrNull
                  ?.name ??
              settings.speechModelId;
    final version = update.current.isEmpty ? null : update.current;

    return SectionPage(
      title: 'About',
      subtitle: caps.say('Hark runs on this Mac. Nothing you say leaves it.'),
      children: [
        Row(
          children: [
            const HarkMark(size: 44),
            const SizedBox(width: 14),
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Hark', style: HarkType.heading.copyWith(color: c.text)),
                if (version != null)
                  Text(
                    'Version $version',
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
              ],
            ),
          ],
        ),
        SettingGroup(
          children: [
            SettingRow(title: 'Hark version', trailing: _Value(version ?? '—')),
            if (!caps.android)
              SettingRow(
                title: 'Settings app version',
                trailing: _Value(settingsVersion ?? '—'),
              ),
            SettingRow(
              title: 'Speech engine',
              description: 'The model that turns your voice into text.',
              trailing: _Value(engine ?? '—'),
            ),
            SettingRow(
              title: 'Data folder',
              description: paths?.dataDir,
              trailing: !caps.hasFolders
                  ? null
                  : HarkButton(
                      label: 'Reveal in ${caps.fileManager}',
                      onPressed: paths == null
                          ? null
                          : () => revealPath(ref, paths.dataDir),
                    ),
            ),
            if (caps.hasFolders)
              SettingRow(
                title: 'Logs',
                description: paths?.logDir,
                trailing: !caps.hasFolders
                    ? null
                    : HarkButton(
                        label: 'Reveal in ${caps.fileManager}',
                        onPressed: paths == null
                            ? null
                            : () => revealPath(ref, paths.logDir),
                      ),
              ),
          ],
        ),
        Semantics(
          header: true,
          child: Text('Updates', style: HarkType.large.copyWith(color: c.text)),
        ),
        SettingGroup(
          children: [
            SettingRow(
              title: updateHeadline(update, now),
              trailing: _UpdateAction(
                update: update,
                reachable: reachable,
                onCheck: agent.checkForUpdates,
                onUpdate: agent.downloadUpdate,
                onCancel: agent.cancelUpdate,
                onInstall: agent.installUpdate,
                installLabel: caps.android ? 'Install' : 'Restart and update',
              ),
            ),
            if (!signingReady && !caps.android)
              const Padding(
                padding: EdgeInsets.fromLTRB(16, 0, 16, 10),
                child: InlineError(message: signingNotice),
              ),
            if (update.phase == UpdatePhase.downloading)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 14),
                child: DownloadBar(
                  value: update.percent / 100,
                  label: 'Downloading',
                ),
              ),
            if (update.phase == UpdatePhase.installing)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 4, 16, 14),
                child: Row(
                  children: [
                    const HarkSpinner(),
                    const SizedBox(width: 10),
                    Text(
                      caps.android ? 'Updating…' : 'Updating… Hark will reopen',
                    ),
                  ],
                ),
              ),
            if (update.phase == UpdatePhase.ready && update.reason != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 10),
                child: InlineError(message: update.reason!),
              ),
            if (update.phase == UpdatePhase.failed)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 0, 16, 10),
                child: InlineError(
                  message: update.reason ?? 'Something went wrong',
                  onRetry: reachable ? agent.checkForUpdates : null,
                ),
              ),
            if (const {
                  UpdatePhase.available,
                  UpdatePhase.downloading,
                  UpdatePhase.ready,
                }.contains(update.phase) &&
                (update.notes ?? '').trim().isNotEmpty)
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 4, 16, 16),
                child: ReleaseNotes(
                  markdown: update.notes!,
                  onLink: system.openUrl,
                ),
              ),
            SettingRow(
              title: 'Check automatically',
              description: caps.android
                  ? 'Looks for a new version when Hark opens. It only contacts github.com, and never installs by itself.'
                  : 'Looks for a new version when Hark starts and once a day. It only contacts github.com, and never installs by itself.',
              trailing: HarkSwitch(
                semanticLabel: 'Check automatically',
                value: settings?.autoCheckUpdates ?? true,
                onChanged: settings == null
                    ? null
                    : (v) => ref
                          .read(settingsProvider.notifier)
                          .change((s) => s.copyWith(autoCheckUpdates: v)),
              ),
            ),
          ],
        ),
        Wrap(
          children: [
            HarkButton(
              label: 'Release notes on GitHub',
              variant: HarkButtonVariant.ghost,
              onPressed: () => system.openUrl(update.url ?? releasesUrl),
            ),
            HarkButton(
              label: 'Source on GitHub',
              variant: HarkButtonVariant.ghost,
              onPressed: () => system.openUrl(repoUrl),
            ),
          ],
        ),
      ],
    );
  }
}

class _Value extends StatelessWidget {
  const _Value(this.text);

  final String text;

  @override
  Widget build(BuildContext context) => Text(
    text,
    style: HarkType.tabularOf(
      HarkType.label,
    ).copyWith(color: HarkColors.of(context).muted),
  );
}

class _UpdateAction extends StatelessWidget {
  const _UpdateAction({
    required this.update,
    required this.reachable,
    required this.onCheck,
    required this.onUpdate,
    required this.onCancel,
    required this.onInstall,
    this.installLabel = 'Restart and update',
  });

  final UpdateStatus update;
  final bool reachable;
  final VoidCallback onCheck;
  final VoidCallback onUpdate;
  final VoidCallback onCancel;
  final VoidCallback onInstall;
  final String installLabel;

  @override
  Widget build(BuildContext context) {
    VoidCallback? only(VoidCallback f) => reachable ? f : null;
    return switch (update.phase) {
      UpdatePhase.checking => const HarkButton(
        label: 'Checking…',
        onPressed: null,
      ),
      UpdatePhase.available => HarkButton(
        label: 'Update',
        variant: HarkButtonVariant.primary,
        onPressed: only(onUpdate),
      ),
      UpdatePhase.downloading => HarkButton(
        label: 'Cancel',
        onPressed: only(onCancel),
      ),
      UpdatePhase.ready => HarkButton(
        label: installLabel,
        variant: HarkButtonVariant.primary,
        onPressed: only(onInstall),
      ),
      UpdatePhase.installing => const SizedBox.shrink(),
      _ => HarkButton(label: 'Check for updates', onPressed: only(onCheck)),
    };
  }
}
