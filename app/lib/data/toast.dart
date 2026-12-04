import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

@immutable
class ToastMessage {
  const ToastMessage(this.id, this.text, {this.actionLabel, this.onAction});

  final int id;
  final String text;
  final String? actionLabel;
  final VoidCallback? onAction;
}

const toastDuration = Duration(seconds: 5);

/// The one toast on screen; a new one replaces the old.
class ToastController extends Notifier<ToastMessage?> {
  Timer? _timer;
  int _next = 0;

  @override
  ToastMessage? build() {
    ref.onDispose(() => _timer?.cancel());
    return null;
  }

  void show(String text, {String? actionLabel, VoidCallback? onAction}) {
    _timer?.cancel();
    final id = _next++;
    state = ToastMessage(
      id,
      text,
      actionLabel: actionLabel,
      onAction: onAction,
    );
    _timer = Timer(toastDuration, () => dismiss(id));
  }

  void dismiss([int? id]) {
    if (id != null && state?.id != id) return;
    _timer?.cancel();
    state = null;
  }
}

final toastProvider = NotifierProvider<ToastController, ToastMessage?>(
  ToastController.new,
);
