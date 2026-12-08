#include "../include/svdpi.h"

// IEEE 1800-2023 DPI-C Exported Foreign Shared Library Routines

DPI_DLLESPEC int foreign_c_multiplier(int a, int b) {
    return a * b;
}

DPI_DLLESPEC void foreign_c_invert_vector(const svLogicVecVal* in, svLogicVecVal* out) {
    if (in && out) {
        out->aval = ~(in->aval);
        out->bval = in->bval;
    }
}

DPI_DLLESPEC int foreign_c_sum_open_array(const svOpenArrayHandle h) {
    int sum = 0;
    int size = svSize(h, 1);
    for (int i = 0; i < size; i++) {
        svBitVecVal val = 0;
        svGetBitArrElem1VecVal(&val, h, i);
        sum += (int)val;
    }
    return sum;
}
