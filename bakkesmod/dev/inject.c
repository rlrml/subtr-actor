#include <windows.h>
#include <tlhelp32.h>
#include <stdio.h>
#include <wchar.h>

static DWORD find_process(const wchar_t *name) {
  HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
  PROCESSENTRY32W entry = {.dwSize = sizeof(entry)};
  DWORD pid = 0;
  if (Process32FirstW(snapshot, &entry)) {
    do {
      if (_wcsicmp(entry.szExeFile, name) == 0) {
        pid = entry.th32ProcessID;
        break;
      }
    } while (Process32NextW(snapshot, &entry));
  }
  CloseHandle(snapshot);
  return pid;
}

int wmain(int argc, wchar_t **argv) {
  if (argc < 3) {
    fwprintf(stderr, L"usage: inject <process.exe> <dll path>\n");
    return 2;
  }
  DWORD pid = find_process(argv[1]);
  if (!pid) {
    fwprintf(stderr, L"process not found: %ls\n", argv[1]);
    return 1;
  }
  HANDLE process = OpenProcess(PROCESS_ALL_ACCESS, FALSE, pid);
  if (!process) {
    fwprintf(stderr, L"OpenProcess failed: %lu\n", GetLastError());
    return 1;
  }
  SIZE_T bytes = (wcslen(argv[2]) + 1) * sizeof(wchar_t);
  void *remote = VirtualAllocEx(process, NULL, bytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
  if (!remote || !WriteProcessMemory(process, remote, argv[2], bytes, NULL)) {
    fwprintf(stderr, L"remote write failed: %lu\n", GetLastError());
    return 1;
  }
  HANDLE thread = CreateRemoteThread(
      process, NULL, 0,
      (LPTHREAD_START_ROUTINE)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "LoadLibraryW"),
      remote, 0, NULL);
  if (!thread) {
    fwprintf(stderr, L"CreateRemoteThread failed: %lu\n", GetLastError());
    return 1;
  }
  WaitForSingleObject(thread, 30000);
  DWORD exitCode = 0;
  GetExitCodeThread(thread, &exitCode);
  wprintf(L"injected %ls into pid %lu (LoadLibraryW low dword=0x%lx)\n", argv[2], pid, exitCode);
  return exitCode == 0 ? 1 : 0;
}
