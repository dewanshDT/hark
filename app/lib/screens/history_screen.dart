import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/providers.dart';
import '../ui/ui.dart';
import 'section_page.dart';

class HistoryScreen extends ConsumerWidget {
  const HistoryScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final count = ref.watch(historyCountProvider).value;
    return SectionPage(
      title: 'History',
      subtitle: count == null
          ? 'What you said, only on this Mac.'
          : '$count dictations, only on this Mac.',
      children: [
        const HarkTextField(
          hint: 'Search what you said',
          icon: HarkIcons.search,
        ),
        EmptyState(
          title: 'History arrives next',
          body: const Text('The list, filters and day groups are built later.'),
        ),
      ],
    );
  }
}
