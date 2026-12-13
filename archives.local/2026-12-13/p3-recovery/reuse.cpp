#include <windows.h>
#include <d3d11.h>
#include <dxgi1_6.h>
#include <dxgidebug.h>
#include <psapi.h>
#include <cstdio>
#include <chrono>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;
using Clock=std::chrono::steady_clock;
#define OK(x) if(FAILED(x))return __LINE__
int main(int argc,char** argv){
 bool keep=argv[1][0]=='k',debug=argv[2][0]=='d';
 ComPtr<IDXGIFactory6> factory;ComPtr<IDXGIAdapter1> adapter;
 puts("round,setup_us,device_us,commit,working,beforeCommit,beforeWorking");
 for(int i=0;i<9;i++){
 PROCESS_MEMORY_COUNTERS_EX2 pre{},post{};
 if(!GetProcessMemoryInfo(GetCurrentProcess(),(PROCESS_MEMORY_COUNTERS*)&pre,sizeof(pre)))return 1;
 auto t=Clock::now();
 if(!factory){OK(CreateDXGIFactory2(debug?DXGI_CREATE_FACTORY_DEBUG:0,IID_PPV_ARGS(&factory))); OK(factory->EnumAdapters1(0,&adapter));}
 DXGI_ADAPTER_DESC1 desc{}; OK(adapter->GetDesc1(&desc));if(desc.VendorId!=0x1002||desc.DeviceId!=0x15bf)return 2;
 auto start=Clock::now();
 ComPtr<ID3D11Device> device;ComPtr<ID3D11DeviceContext> ctx;
 D3D_FEATURE_LEVEL levels[]={D3D_FEATURE_LEVEL_11_1,D3D_FEATURE_LEVEL_11_0,D3D_FEATURE_LEVEL_10_1};
 OK(D3D11CreateDevice(adapter.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT|(debug?D3D11_CREATE_DEVICE_DEBUG:0),levels,3,D3D11_SDK_VERSION,&device,nullptr,&ctx));
 auto end=Clock::now();
 if(!GetProcessMemoryInfo(GetCurrentProcess(),(PROCESS_MEMORY_COUNTERS*)&post,sizeof(post)))return 3;
 printf("%d,%lld,%lld,%zu,%zu,%zu,%zu\n",i,std::chrono::duration_cast<std::chrono::microseconds>(start-t).count(),std::chrono::duration_cast<std::chrono::microseconds>(end-start).count(),post.PrivateUsage,post.PrivateWorkingSetSize,pre.PrivateUsage,pre.PrivateWorkingSetSize);
 ctx.Reset();device.Reset();if(!keep){adapter.Reset();factory.Reset();}Sleep(400);
 }}
