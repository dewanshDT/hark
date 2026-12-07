import 'package:flutter/material.dart';

import 'ui.dart';

class GalleryEntry {
  const GalleryEntry(
    this.title,
    this.widgetName,
    this.note,
    this.builder, {
    this.onStage = false,
  });

  final String title;
  final String widgetName;
  final String note;
  final WidgetBuilder builder;

  /// Rendered over the neutral caption stage rather than the card surface.
  final bool onStage;
}

Widget _state<T>(T initial, Widget Function(T v, void Function(T) set) build) =>
    _Holder<T>(initial: initial, build: build);

class _Holder<T> extends StatefulWidget {
  const _Holder({required this.initial, required this.build});
  final T initial;
  final Widget Function(T v, void Function(T) set) build;

  @override
  State<_Holder<T>> createState() => _HolderState<T>();
}

class _HolderState<T> extends State<_Holder<T>> {
  late T v = widget.initial;

  @override
  Widget build(BuildContext context) =>
      widget.build(v, (n) => setState(() => v = n));
}

final galleryEntries = <GalleryEntry>[
  GalleryEntry(
    'Button',
    'HarkButton',
    'Primary is white, the caption\'s colour. One primary per view. Destructive actions confirm inline; red is reserved for the mic.',
    (_) => Wrap(
      spacing: 10,
      runSpacing: 10,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        HarkButton(
          label: 'Continue',
          variant: HarkButtonVariant.primary,
          onPressed: () {},
        ),
        HarkButton(label: 'Measure again', onPressed: () {}),
        HarkButton(
          label: 'Learn more',
          variant: HarkButtonVariant.ghost,
          onPressed: () {},
        ),
        const HarkButton(label: 'Downloading…', onPressed: null),
        HarkButton(
          label: 'Change shortcut',
          keys: const ['⌘', ','],
          onPressed: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Overlay pill',
    'CaptionAction',
    '40 px tall, on the caption band. Only fn and esc act on Hark, and only while its result is on screen.',
    (_) => Wrap(
      spacing: 10,
      runSpacing: 10,
      children: [
        CaptionAction(
          label: 'Insert',
          primary: true,
          keyLabel: 'fn',
          onPressed: () {},
        ),
        CaptionAction(label: 'Copy', onPressed: () {}),
        CaptionAction(label: 'Show original', onPressed: () {}),
        CaptionAction(label: 'Undo', onPressed: () {}),
        CaptionAction(label: 'Dismiss', keyLabel: 'esc', onPressed: () {}),
      ],
    ),
    onStage: true,
  ),
  GalleryEntry(
    'Status chip',
    'CaptionStatus',
    'Always says how to finish. Red dot only while the mic is live.',
    (_) => const Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 8,
      children: [
        CaptionStatus(kind: CaptionStatusKind.listening, elapsed: '0:04'),
        CaptionStatus(kind: CaptionStatusKind.gettingReady),
        CaptionStatus(kind: CaptionStatusKind.tidying),
        CaptionStatus(kind: CaptionStatusKind.inserted, app: 'Notes'),
        CaptionStatus(kind: CaptionStatusKind.noCatch),
      ],
    ),
    onStage: true,
  ),
  GalleryEntry(
    'Toast',
    'CaptionToast',
    'Shown for 5 s after inserting.',
    (_) => Center(
      child: CaptionToast(
        message: 'Inserted into Notes',
        actionLabel: 'Undo',
        onAction: () {},
      ),
    ),
    onStage: true,
  ),
  GalleryEntry(
    'Keycap',
    'Keycap',
    'Every action that has a key shows it. Combinations are separate caps, never "⌘+C" text.',
    (_) => const Wrap(
      spacing: 6,
      runSpacing: 6,
      children: [
        Keycap('fn'),
        Keycap('⌥'),
        Keycap('Space'),
        Keycap('esc'),
        Keycap('⌘'),
        Keycap('C'),
        Keycap('↵'),
      ],
    ),
  ),
  GalleryEntry(
    'Shortcut recorder',
    'ShortcutField',
    'Warns about clashes, never blocks them.',
    (_) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 10,
      children: [
        ShortcutField(keys: const ['fn'], onChange: () {}),
        ShortcutField(
          keys: const ['fn'],
          recording: true,
          onChange: () {},
          onCancel: () {},
          warning:
              '⌃Space already switches input sources on this Mac. Pick another, or use it anyway.',
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Fields',
    'HarkTextField',
    'Real text fields, labelled for assistive tech.',
    (_) => const Column(
      spacing: 10,
      children: [
        HarkTextField(hint: 'Add a word, e.g. Kubernetes'),
        HarkTextField(hint: 'Search what you said', icon: HarkIcons.search),
        HarkTextField(hint: 'Disabled', enabled: false),
      ],
    ),
  ),
  GalleryEntry(
    'Toggle and choice',
    'HarkSwitch · Segmented',
    'Segmented controls for two or three options.',
    (_) => _state<List<Object>>([true, 'hold', 'centre'], (v, set) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 12,
        children: [
          Row(
            spacing: 10,
            children: [
              HarkSwitch(
                semanticLabel: 'On',
                value: v[0] as bool,
                onChanged: (b) => set([b, v[1], v[2]]),
              ),
              const HarkSwitch(
                semanticLabel: 'Off',
                value: false,
                onChanged: null,
              ),
            ],
          ),
          Segmented<String>(
            semanticLabel: 'Mode',
            value: v[1] as String,
            options: const [
              SegmentOption('hold', 'Hold to talk'),
              SegmentOption('toggle', 'Press to toggle'),
            ],
            onChanged: (s) => set([v[0], s, v[2]]),
          ),
          Segmented<String>(
            semanticLabel: 'Alignment',
            value: v[2] as String,
            options: const [
              SegmentOption('left', 'Left'),
              SegmentOption('centre', 'Centre'),
              SegmentOption('right', 'Right'),
            ],
            onChanged: (s) => set([v[0], v[1], s]),
          ),
        ],
      );
    }),
  ),
  GalleryEntry(
    'Slider',
    'HarkSlider',
    'The value is always printed.',
    (_) => _state<double>(
      20,
      (v, set) => HarkSlider(
        label: 'Text size',
        value: v,
        min: 14,
        max: 40,
        divisions: 26,
        valueText: '${v.round()} px',
        onChanged: set,
      ),
    ),
  ),
  GalleryEntry(
    'Settings row',
    'SettingRow',
    'Label, one line of help, one control.',
    (_) => _state<bool>(
      true,
      (v, set) => SettingGroup(
        children: [
          SettingRow(
            title: 'Open at login',
            description: 'Hark waits in the menu bar using a few MB.',
            trailing: HarkSwitch(
              semanticLabel: 'Open at login',
              value: v,
              onChanged: set,
            ),
          ),
          const SettingRow(
            title: 'Language',
            description: 'What you speak.',
            trailing: Text('English'),
          ),
        ],
      ),
    ),
  ),
  GalleryEntry(
    'Vocabulary',
    'WordChip · ReplaceRow',
    'Heard on the left, meant on the right.',
    (_) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 12,
      children: [
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            WordChip(label: 'Dewansh', onRemove: () {}),
            WordChip(label: 'Storm', onRemove: () {}),
            WordChip(label: 'Wispr Flow', onRemove: () {}),
          ],
        ),
        ReplaceRow(heard: 'Mool Shah', meant: 'Moonshine', onRemove: () {}),
      ],
    ),
  ),
  GalleryEntry(
    'Model card',
    'ModelTile',
    'Accuracy and speed are measured, never relative scores.',
    (_) => Column(
      spacing: 8,
      children: [
        ModelTile(
          name: 'Moonshine Base',
          description: 'Best all-rounder for English · ~460 MB while talking',
          state: ModelTileState.ready,
          accuracy: 91.8,
          speed: 35,
          selected: true,
          onSelect: () {},
        ),
        ModelTile(
          name: 'Whisper Base',
          description: 'Small and steady · ~320 MB',
          state: ModelTileState.downloading,
          progress: 0.42,
          onCancel: () {},
        ),
        ModelTile(
          name: 'Moonshine Tiny',
          description: 'A little less accurate · ~230 MB',
          state: ModelTileState.ready,
          accuracy: 87.7,
          onSelect: () {},
          onMeasure: () {},
        ),
        ModelTile(
          name: 'Whisper Tiny',
          description: 'Small · ~200 MB',
          state: ModelTileState.notDownloaded,
          accuracy: 90.3,
          onDownload: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Model group',
    'ModelGroupHeader',
    'Models for one language, grouped: recommended, others, experimental. Cards that need more memory than this machine has stay in the list, disabled, with the reason.',
    (_) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const ModelGroupHeader(title: 'Recommended for German'),
        ModelTile(
          name: 'Cohere Transcribe',
          description: 'The most accurate for 14 languages',
          state: ModelTileState.notDownloaded,
          recommended: true,
          details: '1.6 GB download · 3.5 GB of memory · Apache-2.0',
          onDownload: () {},
        ),
        const SizedBox(height: 8),
        ModelTile(
          name: 'Parakeet TDT',
          description: 'Most accurate for English',
          state: ModelTileState.ready,
          accuracy: 97,
          speed: 40,
          vocabulary: true,
          details: '461 MB download · 1.5 GB of memory · CC-BY-4.0',
          onSelect: () {},
        ),
        const SizedBox(height: 8),
        const ModelTile(
          name: 'Whisper Turbo',
          description: 'Any of 99 languages',
          state: ModelTileState.notDownloaded,
          unavailable:
              'Needs about 4.8 GB of memory to run well; this machine has 4.0 GB.',
        ),
        const ModelGroupHeader(
          title: 'Experimental',
          note: 'Accuracy is poor in Hindi on every model.',
        ),
        ModelTile(
          name: 'Whisper Turbo',
          description: 'Any of 99 languages',
          state: ModelTileState.notDownloaded,
          experimental: true,
          details: '538 MB download · 2.4 GB of memory · MIT',
          onDownload: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Download bar',
    'DownloadBar',
    'Progress for a model download, with its own label.',
    (_) => const Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 16,
      children: [
        DownloadBar(value: 0.42),
        DownloadBar(value: 0.8, label: 'Downloading the clean-up model'),
      ],
    ),
  ),
  GalleryEntry(
    'Memory meter',
    'MemoryMeter',
    'Example values. Real numbers come from the agent.',
    (_) => const MemoryMeter(
      totalMb: 14,
      caption: 'right now · idle',
      segments: [
        MemorySegment('Hark', 14),
        MemorySegment('Speech model', 460, loaded: false),
        MemorySegment('Clean-up model', 3900, loaded: false),
      ],
    ),
  ),
  GalleryEntry(
    'Sidebar item',
    'NavItem',
    'A dot, never a number, when something needs you.',
    (_) => SizedBox(
      width: 220,
      child: Column(
        spacing: 2,
        children: [
          NavItem(
            icon: HarkIcons.waveform,
            label: 'General',
            selected: true,
            onTap: () {},
          ),
          NavItem(
            icon: HarkIcons.vocabulary,
            label: 'Vocabulary',
            selected: false,
            onTap: () {},
          ),
          NavItem(
            icon: HarkIcons.model,
            label: 'Speech model',
            selected: false,
            attention: true,
            onTap: () {},
          ),
        ],
      ),
    ),
  ),
  GalleryEntry(
    'Permission row',
    'PermissionRow',
    'Amber means action is needed.',
    (_) => Column(
      spacing: 8,
      children: [
        const PermissionRow(
          icon: HarkIcons.mic,
          title: 'Microphone',
          description: 'Allowed',
          state: PermissionState.granted,
        ),
        PermissionRow(
          icon: HarkIcons.keyboard,
          title: 'Accessibility',
          description: "So Hark can type into the app you're using",
          state: PermissionState.needed,
          actionLabel: 'Allow',
          onAction: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Banner',
    'HarkBanner',
    'One banner at a time, with the fix inside it.',
    (_) => HarkBanner(
      message:
          'Cleanup is off on this Mac. It took 2.4 s per sentence, which would make you wait.',
      actions: [
        HarkButton(label: 'Turn on anyway', onPressed: () {}),
        HarkButton(
          label: 'Try the lighter model',
          variant: HarkButtonVariant.ghost,
          onPressed: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Confirmation toast',
    'HarkToast',
    'Confirms Copy, Delete and Insert again at the bottom of the window. Undo stays for 5 s.',
    (_) => Center(
      child: HarkToast(
        message: 'Deleted',
        actionLabel: 'Undo',
        onAction: () {},
      ),
    ),
    onStage: true,
  ),
  GalleryEntry(
    'Inline error',
    'InlineError',
    'What failed, in one line, with Retry beside it.',
    (_) => InlineError(
      message: "Couldn't download the speech model",
      onRetry: () {},
    ),
  ),
  GalleryEntry(
    'Hark mark',
    'HarkMark',
    'The Subtitle caption band. Takes the text colour; used on About.',
    (_) => const Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 16,
      children: [HarkMark(size: 28), HarkMark(), HarkMark(size: 64)],
    ),
  ),
  GalleryEntry(
    'Spinner',
    'HarkSpinner',
    'For work with no progress to show, such as the installer replacing Hark.',
    (_) => const Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 10,
      children: [HarkSpinner(), Text('Updating… Hark will reopen')],
    ),
  ),
  GalleryEntry(
    'Release notes',
    'ReleaseNotes',
    'Headings, bullets, paragraphs, bold, code and links from a release\'s Markdown.',
    (_) => ReleaseNotes(
      markdown:
          "## What's new\n- **Faster start**: the first words land sooner\n- Fixes the `fn` key after sleep. [Details](https://github.com/dewanshDT/hark)\n\nThanks for using Hark.",
      onLink: (_) {},
    ),
  ),
  GalleryEntry(
    'Menu bar hint',
    'MenuBarHint',
    'Shows where Hark lives once its window is closed.',
    (_) => const MenuBarHint(),
  ),
  GalleryEntry(
    'System tray hint',
    'MenuBarHint',
    'The Windows wording of the same strip.',
    (_) => const MenuBarHint(taskbar: true),
  ),
  GalleryEntry(
    'Empty state',
    'EmptyState',
    'Says what will appear and where it lives.',
    (_) => const EmptyState(
      title: 'Nothing here yet',
      body: Wrap(
        alignment: WrapAlignment.center,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: 4,
        children: [
          Text('Hold'),
          Keycap('fn'),
          Text('and talk. What you say shows up here, and only on this Mac.'),
        ],
      ),
    ),
  ),
  GalleryEntry(
    'Caption band',
    'CaptionBand',
    'White Inter 500 on a band cloned per line. The newest two words stay dim until settled; older lines roll away.',
    (_) => const CaptionBand(
      text:
          'so the Mac pass has time to finish. Can you ping Dewansh about the release and the notes from today?',
      size: 16,
    ),
    onStage: true,
  ),
  GalleryEntry(
    'Caption preview',
    'CaptionStage',
    'The Captions page preview: placement, alignment, size, lines, spacing and colours update live.',
    (_) => const CaptionStage(
      text: 'Can you ping Dewansh about the release?',
      size: 16,
      height: 200,
    ),
  ),
  GalleryEntry(
    'Colour swatches',
    'HarkSwatchPicker',
    'Preset colour dots plus a Custom entry that takes and validates a #RRGGBB value.',
    (_) => _state<String>(
      '#FFD60A',
      (v, set) => HarkSwatchPicker(
        semanticLabel: 'Text colour',
        value: v,
        options: const [
          SwatchOption('White', '#FFFFFF'),
          SwatchOption('Yellow', '#FFD60A'),
          SwatchOption('Cyan', '#64D2FF'),
          SwatchOption('Green', '#30D158'),
        ],
        onChanged: set,
      ),
    ),
  ),
  GalleryEntry(
    'Before and after',
    'BeforeAfter',
    'Shown with clean-up so the benefit is concrete. What you said is always kept.',
    (_) => const BeforeAfter(
      said: "um so let's meet on tuesday no wait wednesday at three",
      wrote: "Let's meet on Wednesday at three.",
    ),
  ),
  GalleryEntry(
    'What it fixes',
    'FixChips',
    'The checked list of what clean-up repairs.',
    (_) => const FixChips(
      items: [
        'Punctuation and capitals',
        'Filler words like "um"',
        'Spoken corrections',
        'Repeated words',
        'Your vocabulary',
      ],
    ),
  ),
  GalleryEntry(
    'Choice',
    'ChoiceCard',
    'One of a few exclusive choices with an explanation. Recommended is a badge, never a default you cannot change.',
    (_) => _state<bool>(
      true,
      (v, set) => Column(
        spacing: 8,
        children: [
          ChoiceCard(
            title: 'Hold fn',
            badge: 'Recommended',
            description: 'Hold while you talk, let go to finish.',
            selected: v,
            onSelect: () => set(true),
          ),
          ChoiceCard(
            title: 'Tap fn to start and stop',
            description: 'Tap once to start, tap again to finish.',
            selected: !v,
            onSelect: () => set(false),
          ),
        ],
      ),
    ),
  ),
  GalleryEntry(
    'Inline confirm',
    'InlineConfirm',
    'Destructive actions ask in place, with plain buttons. Never red.',
    (_) => InlineConfirm(
      label: 'Clear all history…',
      question: 'Delete all 1,287 dictations?',
      confirmLabel: 'Delete them',
      onConfirm: () {},
    ),
  ),
  GalleryEntry(
    'Steps',
    'StepDots',
    "Done steps turn green, so you can see how far you've come.",
    (_) => const StepDots(count: 6, current: 2),
  ),
  GalleryEntry(
    'Step bars',
    'StepBars',
    'The phone\'s step progress: one bar per step, full width.',
    (_) => const StepBars(count: 4, current: 1),
  ),
  GalleryEntry(
    'Navigation row',
    'NavRow',
    'Opens a page. Title, the current state in one line, a chevron; 56 px tall for touch.',
    (_) => SettingGroup(
      children: [
        NavRow(
          title: 'Captions',
          description: 'Above the keyboard · 17 px',
          onTap: () {},
        ),
        NavRow(
          title: 'General',
          description: 'One permission is missing',
          attention: true,
          onTap: () {},
        ),
      ],
    ),
  ),
  GalleryEntry(
    'Icons',
    'HarkIcon',
    '20 px grid, 1.6 px round strokes. The caption band is the Hark mark.',
    (context) => Wrap(
      spacing: 14,
      runSpacing: 14,
      children: [
        for (final i in HarkIcons.values)
          HarkIcon(i, size: 20, color: HarkColors.of(context).text),
      ],
    ),
  ),
  GalleryEntry(
    'History row',
    'HistoryRow',
    'One line that expands in place to the raw text (removed words struck through) and its actions.',
    (_) => _state<bool>(
      true,
      (open, set) => Column(
        children: [
          DayHeader(label: 'Today', count: 2, onClear: () {}),
          HistoryRow(
            time: '10:42',
            app: 'Notes',
            text: 'So the plan is, we ship on Monday.',
            raw: 'um so the plan is we ship on monday',
            expanded: open,
            onToggle: () => set(!open),
            onCopy: () {},
            onInsertAgain: () {},
            onCopyRaw: () {},
            onAddReplacement: (_, _) {},
            onDelete: () {},
          ),
          HistoryRow(
            time: '09:15',
            app: 'Slack',
            text: 'Thanks for the quick turnaround.',
            raw: 'thanks for the quick turnaround',
            expanded: false,
            onToggle: () {},
            onCopy: () {},
            onInsertAgain: () {},
            onCopyRaw: () {},
            onAddReplacement: (_, _) {},
            onDelete: () {},
          ),
        ],
      ),
    ),
  ),
  GalleryEntry(
    'Day header',
    'DayHeader',
    'Sticky in the list. Clear day confirms inline and is never red.',
    (_) => DayHeader(label: 'Yesterday', count: 12, onClear: () {}),
  ),
  GalleryEntry(
    'Replace form',
    'ReplaceWordForm',
    'Heard to meant; adds a vocabulary replacement.',
    (_) => ReplaceWordForm(
      initialHeard: 'Mool Shah',
      onAdd: (_, _) {},
      onCancel: () {},
    ),
  ),
  GalleryEntry(
    'Select',
    'HarkSelect',
    'A button that opens a keyboard-navigable menu.',
    (_) => _state<String?>(
      null,
      (v, set) => HarkSelect<String?>(
        semanticLabel: 'App',
        value: v,
        onChanged: set,
        options: const [
          SelectOption(null, 'All apps'),
          SelectOption('Notes', 'Notes'),
          SelectOption('Slack', 'Slack'),
        ],
      ),
    ),
  ),
];

class ComponentCard extends StatelessWidget {
  const ComponentCard({super.key, required this.entry});

  final GalleryEntry entry;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(HarkRadius.card),
        border: Border.all(color: c.line),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        spacing: 14,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            crossAxisAlignment: CrossAxisAlignment.baseline,
            textBaseline: TextBaseline.alphabetic,
            children: [
              Text(
                entry.title,
                style: HarkType.body.copyWith(
                  color: c.text,
                  fontWeight: FontWeight.w600,
                ),
              ),
              Text(
                entry.widgetName,
                style: HarkType.small.copyWith(color: c.muted),
              ),
            ],
          ),
          if (entry.onStage)
            Container(
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: c.stage,
                borderRadius: BorderRadius.circular(12),
              ),
              child: entry.builder(context),
            )
          else
            entry.builder(context),
          Text(entry.note, style: HarkType.small.copyWith(color: c.muted)),
        ],
      ),
    );
  }
}

/// The whole component sheet, in the three-column layout of the design canvas.
class ComponentSheet extends StatelessWidget {
  const ComponentSheet({super.key, this.columns = 3});

  final int columns;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final cols = List.generate(columns, (_) => <Widget>[]);
    for (var i = 0; i < galleryEntries.length; i++) {
      cols[i % columns].add(ComponentCard(entry: galleryEntries[i]));
    }
    return Container(
      color: c.ground,
      padding: const EdgeInsets.all(48),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 24,
        children: [
          for (final col in cols)
            Expanded(
              child: Column(
                spacing: 24,
                mainAxisSize: MainAxisSize.min,
                children: col,
              ),
            ),
        ],
      ),
    );
  }
}
