// R&S Studio X2 wrapper for Intel XeGTAO (MIT License).
// Compiled with dxc.exe -T cs_6_6 -E main -HV 2021 -O3.
#define VA_PI       (3.1415926535897932384626433832795)
#define VA_SATURATE saturate
#define XE_GTAO_USE_HALF_FLOAT_PRECISION 0
#include "XeGTAO.hlsli"

cbuffer XeGtaoCB : register(b0)
{
    GTAOConstants g_GTAOConsts;
};

Texture2D<float>            g_srcWorkingDepth   : register(t0);
Texture2D<float3>           g_srcNormalmap      : register(t1);
SamplerState                g_samplerPointClamp : register(s0);
RWTexture2D<uint>           g_outWorkingAOTerm  : register(u0);
RWTexture2D<unorm float>    g_outWorkingEdges   : register(u1);

[numthreads(XE_GTAO_NUMTHREADS_X, XE_GTAO_NUMTHREADS_Y, 1)]
void main(uint2 dispatchThreadID : SV_DispatchThreadID)
{
    if (any(dispatchThreadID >= (uint2)g_GTAOConsts.ViewportSize))
        return;
    const lpfloat2 localNoise = (lpfloat2)0.0;
    const lpfloat3 viewNormal = normalize(g_srcNormalmap.Load(int3(dispatchThreadID, 0)) * 2.0 - 1.0);
    XeGTAO_MainPass(
        dispatchThreadID,
        2.0,
        2.0,
        localNoise,
        viewNormal,
        g_GTAOConsts,
        g_srcWorkingDepth,
        g_samplerPointClamp,
        g_outWorkingAOTerm,
        g_outWorkingEdges);
}
