#include "clock-hook-command.h"

int main() {
    const wchar_t* identifier = L"dev.worlt.argusnexus.test.fixture-1";
    const struct {
        const wchar_t* command;
        bool accepted;
    } cases[] = {
        {L"argus.exe --hidden --test --identifier dev.worlt.argusnexus.test.fixture-1 --stop-after 5", true},
        {L"argus.exe --hidden --fixture \"fixtures/--test.json\" --identifier dev.worlt.argusnexus.test.fixture-1", true},
        {L"argus.exe --hidden --page \"preview --test\" --identifier dev.worlt.argusnexus.test.fixture-1", false},
        {L"argus.exe --hidden --not-test --identifier dev.worlt.argusnexus.test.fixture-1", false},
        {L"argus.exe --hidden --test --identifier-other dev.worlt.argusnexus.test.fixture-1", false},
        {L"argus.exe --hidden --test --identifier dev.worlt.argusnexus.test.fixture-1 --identifier dev.other.test.foreign", false},
        {L"argus.exe --hidden --test --identifier dev.other.test.foreign", false},
        {L"argus.exe --hidden --identifier dev.worlt.argusnexus.test.fixture-1", false},
        {L"argus.exe --hidden --test --identifier dev.worlt.argusnexus.test.fixture-1 --argus-service", false},
        {L"argus.exe --hidden --test --identifier", false},
    };
    for (const auto& test : cases) {
        if (is_isolated_test_command(test.command, identifier) != test.accepted) return 1;
    }
    return 0;
}
