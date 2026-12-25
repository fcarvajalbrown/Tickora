#include <windows.h>
#include <d3d12.h>

#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

static ID3D12RootSignature* root_signature(ID3D12Device* device, ID3DBlob* bytes)
{
    ID3D12RootSignature* signature = nullptr;
    HRESULT result = device->CreateRootSignature(0, bytes->GetBufferPointer(), bytes->GetBufferSize(), IID_PPV_ARGS(&signature));
    if (FAILED(result)) {
        std::printf("CreateRootSignature failed: %08lx\n", result);
        std::exit(2);
    }
    return signature;
}

static ID3DBlob* numbered_bytes(int number)
{
    D3D12_ROOT_PARAMETER constants = {};
    constants.ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
    constants.Constants.ShaderRegister = static_cast<UINT>(number);
    constants.Constants.Num32BitValues = 1;
    D3D12_ROOT_SIGNATURE_DESC description = {};
    description.NumParameters = 1;
    description.pParameters = &constants;
    ID3DBlob* bytes = nullptr;
    D3D12SerializeRootSignature(&description, D3D_ROOT_SIGNATURE_VERSION_1, &bytes, nullptr);
    return bytes;
}

int main(int count, char** words)
{
    std::string mode = count > 1 ? words[1] : "race";
    int threads = count > 2 ? std::atoi(words[2]) : 6;
    int rounds = count > 3 ? std::atoi(words[3]) : 2000;
    bool validated = mode != "nolayer";
    bool named = mode != "unnamed";
    bool locked = mode == "locked";
    if (validated) {
        ID3D12Debug* debug = nullptr;
        if (FAILED(D3D12GetDebugInterface(IID_PPV_ARGS(&debug)))) {
            std::printf("the debug layer is not installed\n");
            return 2;
        }
        debug->EnableDebugLayer();
    }
    ID3D12Device* first = nullptr;
    ID3D12Device* second = nullptr;
    if (FAILED(D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&first))) || FAILED(D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&second)))) {
        std::printf("no device\n");
        return 2;
    }
    D3D12_ROOT_SIGNATURE_DESC empty = {};
    ID3DBlob* bytes = nullptr;
    D3D12SerializeRootSignature(&empty, D3D_ROOT_SIGNATURE_VERSION_1, &bytes, nullptr);
    ID3D12RootSignature* one = root_signature(first, bytes);
    ID3D12RootSignature* other = root_signature(second, bytes);
    std::printf("%s: two device requests gave one device: %s; two equal root signatures are one object: %s\n", mode.c_str(), first == second ? "yes" : "no", one == other ? "yes" : "no");
    std::fflush(stdout);
    std::vector<ID3DBlob*> fresh;
    for (int round = 0; round < rounds; ++round) {
        fresh.push_back(numbered_bytes(round));
    }
    std::mutex naming;
    std::atomic<int> arrived{0};
    std::vector<std::thread> running;
    for (int thread = 0; thread < threads; ++thread) {
        running.emplace_back([&, thread] {
            std::wstring name = L"pipeline layout of thread " + std::to_wstring(thread) + std::wstring(90, L'x');
            for (int round = 0; round < rounds; ++round) {
                ID3D12RootSignature* mine = root_signature(first, fresh[round]);
                arrived.fetch_add(1);
                while (arrived.load() < (round * 2 + 1) * threads) {
                }
                if (named) {
                    std::unique_lock<std::mutex> guard(naming, std::defer_lock);
                    if (locked) {
                        guard.lock();
                    }
                    mine->SetName(name.c_str());
                }
                arrived.fetch_add(1);
                while (arrived.load() < (round * 2 + 2) * threads) {
                }
                mine->Release();
            }
        });
    }
    for (std::thread& thread : running) {
        thread.join();
    }
    std::printf("finished\n");
    return 0;
}
