#include "IllustratorSDK.h"
#include "CTTextRecoverySuites.h"

extern "C" {
SPBlocksSuite* sSPBlocks = nullptr;
AIMenuSuite* sAIMenu = nullptr;
AIUnicodeStringSuite* sAIUnicodeString = nullptr;
}

// Keep startup suite requirements identical to official MenuPlay so Illustrator
// never rejects the plugin due to early-boot suite ordering or optional ATE suite churn.
ImportSuite gImportSuites[] = {
    kSPBlocksSuite, kSPBlocksSuiteVersion, &sSPBlocks,
    kAIMenuSuite, kAIMenuSuiteVersion, &sAIMenu,
    kAIUnicodeStringSuite, kAIUnicodeStringVersion, &sAIUnicodeString,
    nullptr, 0, nullptr
};
