import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support.dart';

void main() {
  testWidgets('regaining focus asks the agent for a fresh status', (t) async {
    final rig = Rig();
    await rig.pump(t, '/settings/general');
    final before = rig.agent.refreshes;
    t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await t.pump();
    expect(rig.agent.refreshes, before + 1);
  });
}
