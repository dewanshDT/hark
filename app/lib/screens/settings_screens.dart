import 'package:flutter/material.dart';

import '../app/sections.dart';
import '../data/models.dart';
import 'settings/about.dart';
import 'settings/captions.dart';
import 'settings/general.dart';
import 'settings/history_settings.dart';
import 'settings/memory.dart';
import 'settings/models.dart';
import 'settings/vocabulary.dart';

Widget settingsBody(SettingsSection section) => switch (section) {
  SettingsSection.general => const GeneralSection(),
  SettingsSection.captions => const CaptionsSection(),
  SettingsSection.speechModel => const ModelSection(kind: ModelKind.speech),
  SettingsSection.cleanup => const ModelSection(kind: ModelKind.cleanup),
  SettingsSection.vocabulary => const VocabularySection(),
  SettingsSection.memory => const MemorySection(),
  SettingsSection.history => const HistorySettingsSection(),
  SettingsSection.about => const AboutSection(),
};
