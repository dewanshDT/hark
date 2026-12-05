import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// Frees the fn key from macOS (emoji picker) in one click, with Keyboard
/// Settings as the fallback. Shows a done state once the setting is read back.
class FnKeyRow extends ConsumerWidget {
  const FnKeyRow({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final fn = ref.watch(fnKeyProvider);
    final state = fn.value;
    if (state == FnKeyState.unsupported) return const SizedBox.shrink();
    final c = HarkColors.of(context);
    final failed = fn.hasError;
    final free = state == FnKeyState.free;
    return SettingGroup(
      children: [
        SettingRow(
          title: free
              ? 'fn is free for Hark'
              : 'macOS opens the emoji picker when you press fn',
          description: free
              ? 'macOS does nothing when you press fn. If the emoji picker still appears, log out and back in.'
              : failed
              ? "Hark couldn't change it. Set \"Press fn key to\" to \"Do Nothing\" in Keyboard settings."
              : 'Hark can set "Press fn key to" to "Do Nothing" for you, or you can pick another shortcut later in settings.',
          trailing: free
              ? Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 6,
                  children: [
                    HarkIcon(HarkIcons.check, size: 16, color: c.done),
                    Text('Done', style: HarkType.label.copyWith(color: c.text)),
                  ],
                )
              : Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 8,
                  children: [
                    HarkButton(
                      label: 'Open Keyboard Settings',
                      onPressed: () => ref
                          .read(agentRepositoryProvider)
                          .openKeyboardSettings(),
                    ),
                    HarkButton(
                      label: 'Use fn for Hark',
                      variant: HarkButtonVariant.primary,
                      onPressed: fn.isLoading
                          ? null
                          : () => ref.read(fnKeyProvider.notifier).free(),
                    ),
                  ],
                ),
        ),
      ],
    );
  }
}
