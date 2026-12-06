import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/providers.dart';

/// Shows [path] in Finder or File Explorer. The one place Settings reveals folders from.
Future<void> revealPath(WidgetRef ref, String path) =>
    ref.read(systemRepositoryProvider).reveal(path);

/// Shows Hark's data folder in Finder or File Explorer.
Future<void> revealDataFolder(WidgetRef ref) async {
  final paths = await ref.read(aboutPathsProvider.future);
  await revealPath(ref, paths.dataDir);
}
