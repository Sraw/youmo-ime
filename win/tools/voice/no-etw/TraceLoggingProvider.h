// In place of the Windows SDK's, first on the include path: nothing tells Windows' event tracing what is recognized.
// onnxruntime registers its providers whatever onnxruntime_USE_TELEMETRY is.
#pragma once
#include <windows.h>
#include <evntprov.h>

typedef const struct NoProvider* TraceLoggingHProvider;
#define TRACELOGGING_DECLARE_PROVIDER(handle) extern "C" const TraceLoggingHProvider handle
#define TRACELOGGING_DEFINE_PROVIDER(handle, name, id, ...) extern "C" const TraceLoggingHProvider handle = nullptr
inline HRESULT TraceLoggingRegister(TraceLoggingHProvider) { return S_OK; }
inline HRESULT TraceLoggingRegisterEx(TraceLoggingHProvider, PENABLECALLBACK, void*) { return S_OK; }
inline void TraceLoggingUnregister(TraceLoggingHProvider) {}
#define TraceLoggingWrite(...) ((void)0)
