import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../app/sections.dart';
import '../data/platform.dart';
import '../ui/ui.dart';

/// The Back row of a phone page; the Mac has the sidebar instead.
class PhoneBackRow extends StatelessWidget {
  const PhoneBackRow({super.key, required this.title});

  final String title;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Row(
      children: [
        Semantics(
          button: true,
          label: 'Back',
          child: InkResponse(
            onTap: () => context.go(homePath),
            radius: 24,
            child: SizedBox(
              width: 48,
              height: 48,
              child: Center(
                child: Transform.flip(
                  flipX: true,
                  child: HarkIcon(
                    HarkIcons.chevronRight,
                    size: 22,
                    color: c.focus,
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(width: 4),
        Expanded(
          child: Semantics(
            header: true,
            child: Text(title, style: HarkType.heading.copyWith(color: c.text)),
          ),
        ),
      ],
    );
  }
}

class SectionPage extends ConsumerWidget {
  const SectionPage({
    super.key,
    required this.title,
    required this.subtitle,
    required this.children,
  });

  final String title;
  final String subtitle;
  final List<Widget> children;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final compact = ref.watch(platformCapabilitiesProvider).compact;
    final sub = Text(
      subtitle,
      style: HarkType.label.copyWith(
        color: c.muted,
        fontWeight: FontWeight.w400,
        height: 1.5,
      ),
    );
    return Container(
      color: c.surface,
      child: SingleChildScrollView(
        padding: compact
            ? const EdgeInsets.fromLTRB(16, 8, 16, 24)
            : const EdgeInsets.symmetric(horizontal: 40, vertical: 32),
        child: Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 760),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (compact) ...[
                  PhoneBackRow(title: title),
                  const SizedBox(height: 4),
                ] else ...[
                  Semantics(
                    header: true,
                    child: Text(
                      title,
                      style: HarkType.heading.copyWith(color: c.text),
                    ),
                  ),
                  const SizedBox(height: 6),
                ],
                sub,
                for (final w in children) ...[
                  SizedBox(height: compact ? 18 : 22),
                  w,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
