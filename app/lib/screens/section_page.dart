import 'package:flutter/material.dart';

import '../ui/ui.dart';

class SectionPage extends StatelessWidget {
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
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Container(
      color: c.surface,
      child: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 40, vertical: 32),
        child: Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 760),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Semantics(
                  header: true,
                  child: Text(
                    title,
                    style: HarkType.heading.copyWith(color: c.text),
                  ),
                ),
                const SizedBox(height: 6),
                Text(
                  subtitle,
                  style: HarkType.label.copyWith(
                    color: c.muted,
                    fontWeight: FontWeight.w400,
                    height: 1.5,
                  ),
                ),
                for (final w in children) ...[const SizedBox(height: 22), w],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
