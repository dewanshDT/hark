#include <flutter/dart_project.h>
#include <flutter/flutter_view_controller.h>
#include <windows.h>

#include "flutter_window.h"
#include "utils.h"

int APIENTRY wWinMain(_In_ HINSTANCE instance, _In_opt_ HINSTANCE prev,
                      _In_ wchar_t *command_line, _In_ int show_command) {
  // One Settings window: a second launch brings the first to the front and exits.
  HANDLE single = ::CreateMutexW(nullptr, TRUE, L"Local\\dev.dewansh.hark.settings");
  if (single != nullptr && ::GetLastError() == ERROR_ALREADY_EXISTS) {
    for (int i = 0; i < 20; i++) {
      HWND existing = ::FindWindowW(L"FLUTTER_RUNNER_WIN32_WINDOW", L"Hark Settings");
      if (existing != nullptr) {
        if (::IsIconic(existing)) ::ShowWindow(existing, SW_RESTORE);
        ::SetForegroundWindow(existing);
        break;
      }
      ::Sleep(100);
    }
    return EXIT_SUCCESS;
  }

  // Attach to console when present (e.g., 'flutter run') or create a
  // new console when running with a debugger.
  if (!::AttachConsole(ATTACH_PARENT_PROCESS) && ::IsDebuggerPresent()) {
    CreateAndAttachConsole();
  }

  // Initialize COM, so that it is available for use in the library and/or
  // plugins.
  ::CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

  flutter::DartProject project(L"data");

  std::vector<std::string> command_line_arguments =
      GetCommandLineArguments();

  project.set_dart_entrypoint_arguments(std::move(command_line_arguments));

  FlutterWindow window(project);
  Win32Window::Size size(1100, 720);
  RECT work;
  ::SystemParametersInfoW(SPI_GETWORKAREA, 0, &work, 0);
  UINT dpi = ::GetDpiForSystem();
  double scale = dpi / 96.0;
  int x = work.left + ((work.right - work.left) - static_cast<int>(size.width * scale)) / 2;
  int y = work.top + ((work.bottom - work.top) - static_cast<int>(size.height * scale)) / 2;
  Win32Window::Point origin(static_cast<unsigned int>(x > 0 ? x / scale : 0),
                            static_cast<unsigned int>(y > 0 ? y / scale : 0));
  if (!window.Create(L"Hark Settings", origin, size)) {
    return EXIT_FAILURE;
  }
  window.SetQuitOnClose(true);

  ::MSG msg;
  while (::GetMessage(&msg, nullptr, 0, 0)) {
    ::TranslateMessage(&msg);
    ::DispatchMessage(&msg);
  }

  ::CoUninitialize();
  return EXIT_SUCCESS;
}
