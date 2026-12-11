#pragma once

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <shellapi.h>
#include <cwchar>

inline bool is_isolated_test_command(const wchar_t* command, const wchar_t* expected) {
    if (!command || !expected || !*expected) return false;
    int count = 0;
    auto arguments = CommandLineToArgvW(command, &count);
    if (!arguments) return false;

    bool valid = true;
    bool test_mode = false;
    bool test_switch_seen = false;
    bool identifier_seen = false;
    bool identifier_matches = false;
    for (int index = 1; index < count; ++index) {
        const auto argument = arguments[index];
        if (wcscmp(argument, L"--test") == 0) {
            if (test_switch_seen) {
                valid = false;
                break;
            }
            test_switch_seen = true;
            test_mode = true;
            continue;
        }
        if (wcscmp(argument, L"--fixture") == 0) {
            if (index + 1 >= count || (arguments[index + 1][0] == L'-'
                && arguments[index + 1][1] == L'-')) {
                valid = false;
                break;
            }
            ++index;
            test_mode = true;
            continue;
        }
        if (wcscmp(argument, L"--identifier") == 0) {
            if (identifier_seen || index + 1 >= count || (arguments[index + 1][0] == L'-'
                && arguments[index + 1][1] == L'-')) {
                valid = false;
                break;
            }
            identifier_seen = true;
            identifier_matches = wcscmp(arguments[++index], expected) == 0;
            continue;
        }

        if (wcscmp(argument, L"--page") == 0 || wcscmp(argument, L"--stop-after") == 0
            || wcscmp(argument, L"--width") == 0 || wcscmp(argument, L"--height") == 0) {
            if (index + 1 >= count || (arguments[index + 1][0] == L'-'
                && arguments[index + 1][1] == L'-')) {
                valid = false;
                break;
            }
            ++index;
            continue;
        }
        if (wcscmp(argument, L"--hidden") == 0 || wcscmp(argument, L"--control-stdin") == 0
            || wcscmp(argument, L"--startup-trace") == 0
            || wcscmp(argument, L"--opaque-window") == 0) {
            continue;
        }
        valid = false;
        break;
    }
    LocalFree(arguments);
    return valid && test_mode && identifier_seen && identifier_matches;
}
