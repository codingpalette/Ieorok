#define NOMINMAX
#include <windows.h>
#include <wrl/client.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfmediaengine.h>
#include <mfreadwrite.h>
#include <shlwapi.h>
#include <gdiplus.h>
#include <algorithm>
#include <cmath>
#include <new>
#include <cstdint>

using Microsoft::WRL::ComPtr;

namespace {
// Both the GPUI thread (already STA) and background capture workers use MF.
// Delay-load MF so that N editions without the Media Feature Pack can use notes.
struct Media {
    HRESULT com = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    HMODULE platform = LoadLibraryExW(L"mfplat.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    HMODULE reader = LoadLibraryExW(L"mfreadwrite.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    bool ready = (SUCCEEDED(com) || com == RPC_E_CHANGED_MODE) && platform && reader
                 && SUCCEEDED(MFStartup(MF_VERSION));
    ~Media() {
        if (ready) MFShutdown();
        if (reader) FreeLibrary(reader);
        if (platform) FreeLibrary(platform);
        if (SUCCEEDED(com)) CoUninitialize();
    }
};

class Notify final : public IMFMediaEngineNotify {
    LONG refs = 1;
public:
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID iid, void** out) override {
        if (!out) return E_POINTER;
        *out = nullptr;
        if (iid != IID_IUnknown && iid != __uuidof(IMFMediaEngineNotify)) return E_NOINTERFACE;
        *out = static_cast<IMFMediaEngineNotify*>(this);
        AddRef();
        return S_OK;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return InterlockedIncrement(&refs); }
    ULONG STDMETHODCALLTYPE Release() override {
        LONG left = InterlockedDecrement(&refs);
        if (!left) delete this;
        return left;
    }
    HRESULT STDMETHODCALLTYPE EventNotify(DWORD event, DWORD_PTR arg, DWORD) override {
        if (event == MF_MEDIA_ENGINE_EVENT_NOTIFYSTABLESTATE) SetEvent(reinterpret_cast<HANDLE>(arg));
        return S_OK;
    }
};

struct Movie {
    Media runtime;
    HWND child = nullptr;
    ComPtr<IMFMediaEngine> engine;
    RECT last = {};
    ULONGLONG started = GetTickCount64();

    bool open(HWND parent, const wchar_t* path) {
        if (!runtime.ready) return false;
        child = CreateWindowExW(0, L"STATIC", nullptr,
            WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS | SS_BLACKRECT,
            0, 0, 1, 1, parent, nullptr, GetModuleHandleW(nullptr), nullptr);
        if (!child) return false;
        ComPtr<IMFMediaEngineClassFactory> factory;
        ComPtr<IMFAttributes> attr;
        ComPtr<Notify> notify;
        notify.Attach(new(std::nothrow) Notify());
        if (!notify || FAILED(CoCreateInstance(CLSID_MFMediaEngineClassFactory, nullptr,
                CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&factory))) ||
            FAILED(MFCreateAttributes(&attr, 2)) ||
            FAILED(attr->SetUnknown(MF_MEDIA_ENGINE_CALLBACK, notify.Get())) ||
            FAILED(attr->SetUINT64(MF_MEDIA_ENGINE_PLAYBACK_HWND, reinterpret_cast<UINT64>(child))) ||
            FAILED(factory->CreateInstance(0, attr.Get(), &engine))) return false;
        wchar_t url[32768];
        DWORD len = ARRAYSIZE(url);
        if (FAILED(UrlCreateFromPathW(path, url, &len, 0))) return false;
        BSTR src = SysAllocString(url);
        if (!src) return false;
        HRESULT hr = engine->SetSource(src);
        SysFreeString(src);
        return SUCCEEDED(hr) && SUCCEEDED(engine->Load());
    }
    ~Movie() {
        if (engine) engine->Shutdown();
        if (child && IsWindow(child)) DestroyWindow(child);
    }
};
}

extern "C" Movie* movie_open(HWND parent, const wchar_t* path) {
    auto movie = new(std::nothrow) Movie();
    if (movie && movie->open(parent, path)) return movie;
    delete movie;
    return nullptr;
}
extern "C" void movie_close(Movie* m) { delete m; }
extern "C" void movie_bounds(Movie* m, double x, double y, double w, double h) {
    double scale = GetDpiForWindow(m->child) / 96.0;
    RECT r = { lround(x*scale), lround(y*scale), lround(w*scale), lround(h*scale) };
    if (EqualRect(&r, &m->last)) return;
    m->last = r;
    SetWindowPos(m->child, HWND_TOP, r.left, r.top, r.right, r.bottom,
                 SWP_NOACTIVATE | SWP_SHOWWINDOW);
    RECT dest = {0, 0, r.right, r.bottom};
    MFARGB black = {0,0,0,255};
    ComPtr<IMFMediaEngineEx> extended;
    if (SUCCEEDED(m->engine.As(&extended))) extended->UpdateVideoStream(nullptr, &dest, &black);
}
extern "C" double movie_time(Movie* m) { return m->engine->GetCurrentTime(); }
extern "C" bool movie_has_video(Movie* m) { return m->engine->HasVideo() != FALSE; }
extern "C" double movie_length(Movie* m) {
    ComPtr<IMFMediaError> error;
    if (FAILED(m->engine->GetError(&error)) || error) return -1;
    double length = m->engine->GetDuration();
    if (std::isfinite(length) && length > 0) return length;
    return GetTickCount64() - m->started > 30000 ? -1 : 0;
}
extern "C" void movie_seek(Movie* m, double t) { m->engine->SetCurrentTime(t); }
extern "C" float movie_rate(Movie* m) {
    return m->engine->IsPaused() || m->engine->IsEnded() ? 0.f : float(m->engine->GetPlaybackRate());
}
extern "C" void movie_set_rate(Movie* m, float rate) {
    if (rate <= 0) { m->engine->Pause(); return; }
    m->engine->SetPlaybackRate(rate);
    m->engine->Play();
}

namespace {
struct Imaging {
    ULONG_PTR token = 0;
    Imaging() {
        Gdiplus::GdiplusStartupInput input;
        Gdiplus::GdiplusStartup(&token, &input, nullptr);
    }
    ~Imaging() { if (token) Gdiplus::GdiplusShutdown(token); }
};

bool frame(IMFSourceReader* reader, LONGLONG time, Gdiplus::Graphics& g, int x, int y, int width) {
    const DWORD stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM;
    PROPVARIANT pos = {};
    pos.vt = VT_I8;
    pos.hVal.QuadPart = time;
    if (FAILED(reader->SetCurrentPosition(GUID_NULL, pos))) return false;
    // Seek lands on a keyframe. Decode forward, retaining the last frame at EOF.
    ComPtr<IMFSample> sample;
    for (unsigned i = 0; i < 4096; ++i) {
        DWORD flags = 0;
        LONGLONG pts = 0;
        ComPtr<IMFSample> next;
        if (FAILED(reader->ReadSample(stream, 0, nullptr, &flags, &pts, &next)) ||
            (flags & MF_SOURCE_READERF_ERROR)) return false;
        if (next) {
            sample = next;
            if (pts >= time) break;
        }
        if (flags & MF_SOURCE_READERF_ENDOFSTREAM) break;
        if (i == 4095) return false;
    }
    UINT32 w, h;
    ComPtr<IMFMediaType> type;
    ComPtr<IMFMediaBuffer> data;
    if (!sample || FAILED(reader->GetCurrentMediaType(stream, &type)) ||
        FAILED(MFGetAttributeSize(type.Get(), MF_MT_FRAME_SIZE, &w, &h)) ||
        !w || !h || w > 16384 || h > 16384 ||
        FAILED(sample->ConvertToContiguousBuffer(&data))) return false;
    const int height = width * 9 / 16;
    double scale = std::min(double(width)/w, double(height)/h);
    int dw = lround(w*scale), dh = lround(h*scale);
    auto draw = [&](BYTE* top, LONG stride) {
        Gdiplus::Bitmap src(w, h, stride, PixelFormat32bppRGB, top);
        return src.GetLastStatus() == Gdiplus::Ok &&
            g.DrawImage(&src, x+(width-dw)/2, y+(height-dh)/2, dw, dh) == Gdiplus::Ok;
    };
    BYTE* ptr = nullptr;
    LONG pitch = 0;
    ComPtr<IMF2DBuffer> surface;
    if (SUCCEEDED(data.As(&surface)) && SUCCEEDED(surface->Lock2D(&ptr, &pitch))) {
        bool ok = draw(ptr, pitch);
        surface->Unlock2D();
        return ok;
    }
    DWORD size = 0;
    if (FAILED(data->Lock(&ptr, nullptr, &size))) return false;
    pitch = static_cast<LONG>(MFGetAttributeUINT32(type.Get(), MF_MT_DEFAULT_STRIDE, UINT32(-LONG(4*w))));
    auto row = std::abs(static_cast<LONGLONG>(pitch));
    bool ok = row >= 4*w && row*h <= size && draw(pitch < 0 ? ptr + (h-1)*row : ptr, pitch);
    data->Unlock();
    return ok;
}
}

extern "C" void movie_storyboard(const wchar_t* path, const UINT64* times, void* output,
                                 void (*receive)(void*, const BYTE*, size_t)) {
    Media runtime;
    if (!runtime.ready) return;
    Imaging imaging;
    if (!imaging.token) return;
    ComPtr<IMFAttributes> attr;
    ComPtr<IMFSourceReader> reader;
    ComPtr<IMFMediaType> type;
    const DWORD video = MF_SOURCE_READER_FIRST_VIDEO_STREAM;
    if (FAILED(MFCreateAttributes(&attr, 1)) ||
        FAILED(attr->SetUINT32(MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, TRUE)) ||
        FAILED(MFCreateSourceReaderFromURL(path, attr.Get(), &reader)) ||
        FAILED(reader->SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS, FALSE)) ||
        FAILED(reader->SetStreamSelection(video, TRUE)) ||
        FAILED(MFCreateMediaType(&type)) ||
        FAILED(type->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video)) ||
        FAILED(type->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_RGB32)) ||
        FAILED(reader->SetCurrentMediaType(video, nullptr, type.Get()))) return;
    Gdiplus::Bitmap canvas(1920, 540, PixelFormat32bppRGB);
    {
        Gdiplus::Graphics g(&canvas);
        g.Clear(Gdiplus::Color::Black);
        const int x[] = {0,0,480,1440,1440};
        const int y[] = {0,270,0,0,270};
        for (int i = 0; i < 5; ++i)
            if (times[i] > INT64_MAX/10000 ||
                !frame(reader.Get(), times[i]*10000, g, x[i], y[i], i == 2 ? 960 : 480)) return;
    }
    const CLSID png = {0x557cf406,0x1a04,0x11d3,{0x9a,0x73,0,0,0xf8,0x1e,0xf3,0x2e}};
    ComPtr<IStream> out;
    HGLOBAL mem;
    STATSTG stat = {};
    if (FAILED(CreateStreamOnHGlobal(nullptr, TRUE, &out)) ||
        canvas.Save(out.Get(), &png, nullptr) != Gdiplus::Ok ||
        FAILED(out->Stat(&stat, STATFLAG_NONAME)) ||
        FAILED(GetHGlobalFromStream(out.Get(), &mem))) return;
    if (auto bytes = static_cast<const BYTE*>(GlobalLock(mem))) {
        receive(output, bytes, stat.cbSize.QuadPart);
        GlobalUnlock(mem);
    }
}
