/*
 * ============================================================================
 * Accellera Standard Co-Emulation Modeling Interface (SCE-MI) C/C++ API
 * Standard: Accellera SCE-MI Version 2.4 / IEEE Co-Emulation Standard
 * File:     include/scemi.h
 *
 * Description:
 *   Native C ABI declarations for SCE-MI hardware emulation and co-simulation.
 *   Provides transaction pipe proxies, macro-modeling message ports,
 *   controlled clock (cclock) governor, and multi-domain service loop.
 * ============================================================================
 */

#ifndef SCEMI_H
#define SCEMI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#if defined(_WIN32) || defined(__WIN32__)
  #if defined(SCEMI_BUILD_DLL)
    #define SCEMI_API __declspec(dllexport)
  #else
    #define SCEMI_API __declspec(dllimport)
  #endif
#else
  #define SCEMI_API
#endif

/* ------------------------------------------------------------------------- */
/* Type Definitions & Constants                                              */
/* ------------------------------------------------------------------------- */

#define SCEMI_VERSION_MAJOR 2
#define SCEMI_VERSION_MINOR 4

/* Pipe Direction */
typedef enum {
    SCEMI_PIPE_INPUT  = 0, /* Software -> Hardware (Ingress) */
    SCEMI_PIPE_OUTPUT = 1  /* Hardware -> Software (Egress)  */
} SceMiPipeDirection;

/* Opaque Handles */
typedef void* SceMiHandle;
typedef void* SceMiPipeHandle;
typedef void* SceMiMessageInPortHandle;
typedef void* SceMiMessageOutPortHandle;

/* Error Callback Function Pointer */
typedef void (*SceMiErrorCallback)(void* context, const char* error_message, int error_code);

/* Message Output Port Callback Function Pointer */
typedef void (*SceMiMessageOutPortCallback)(void* context, const void* data, unsigned num_bytes);

/* ------------------------------------------------------------------------- */
/* System Life-Cycle Management                                              */
/* ------------------------------------------------------------------------- */

/**
 * Initialize the SCE-MI emulation session.
 * @param version Expected SCE-MI version string (e.g. "2.4")
 * @param err_cb  Error callback for uncaught runtime faults (or NULL)
 * @param context User-defined pointer passed into callbacks
 * @return SceMiHandle Session handle, or NULL on failure
 */
SCEMI_API SceMiHandle scemi_init(const char* version, SceMiErrorCallback err_cb, void* context);

/**
 * Terminate and cleanly flush the SCE-MI co-emulation session.
 * @param handle Emulation session handle
 */
SCEMI_API void scemi_shutdown(SceMiHandle handle);

/**
 * Execute one cycle of the SCE-MI service loop. Dispatches pending incoming
 * messages, drains internal FIFOs, processes callbacks, and synchronizes credits.
 * @param handle Emulation session handle
 * @return 0 on success, non-zero on error or termination signal
 */
SCEMI_API int scemi_service_loop(SceMiHandle handle);

/* ------------------------------------------------------------------------- */
/* Transaction Pipes (Streaming Channel API)                                 */
/* ------------------------------------------------------------------------- */

/**
 * Open or attach to a named transaction pipe.
 * @param handle Session handle
 * @param pipe_name Hierarchical path / name of the pipe (e.g. "tb.dut.rx_pipe")
 * @param bytes_per_element Element size in bytes (e.g. 4 for 32-bit words)
 * @param depth Pipe FIFO capacity in elements
 * @param direction SCEMI_PIPE_INPUT or SCEMI_PIPE_OUTPUT
 * @return SceMiPipeHandle or NULL on error
 */
SCEMI_API SceMiPipeHandle scemi_pipe_c_open(
    SceMiHandle handle,
    const char* pipe_name,
    unsigned bytes_per_element,
    unsigned depth,
    SceMiPipeDirection direction
);

/**
 * Send elements into an input transaction pipe (blocking).
 * @param pipe Pipe handle
 * @param data Buffer containing elements to transmit
 * @param num_elements Number of elements to send
 * @param eom End-Of-Message flag (1 = EOM, 0 = continuation)
 * @return Number of elements successfully written, or negative on error
 */
SCEMI_API int scemi_pipe_c_send(
    SceMiPipeHandle pipe,
    const void* data,
    unsigned num_elements,
    int eom
);

/**
 * Attempt to send elements without blocking.
 * @return Number of elements transferred (0 if FIFO full)
 */
SCEMI_API int scemi_pipe_c_try_send(
    SceMiPipeHandle pipe,
    const void* data,
    unsigned num_elements,
    int eom
);

/**
 * Receive elements from an output transaction pipe (blocking).
 * @param pipe Pipe handle
 * @param data Destination buffer
 * @param num_elements Maximum elements to read
 * @param eom Pointer to receive End-Of-Message indicator
 * @return Number of elements read, or negative on error
 */
SCEMI_API int scemi_pipe_c_receive(
    SceMiPipeHandle pipe,
    void* data,
    unsigned num_elements,
    int* eom
);

/**
 * Attempt to receive elements without blocking.
 * @return Number of elements read (0 if no data available)
 */
SCEMI_API int scemi_pipe_c_try_receive(
    SceMiPipeHandle pipe,
    void* data,
    unsigned num_elements,
    int* eom
);

/**
 * Flush all buffered elements in the pipe directly to the emulator.
 */
SCEMI_API int scemi_pipe_c_flush(SceMiPipeHandle pipe);

/**
 * Close and release the transaction pipe.
 */
SCEMI_API int scemi_pipe_c_close(SceMiPipeHandle pipe);

/* ------------------------------------------------------------------------- */
/* Controlled Clock (cclock) Governor                                        */
/* ------------------------------------------------------------------------- */

/**
 * Advance the controlled clock domain by the specified cycle count.
 * Hardware execution runs for 'cycles' while software waits.
 */
SCEMI_API void scemi_clock_advance(
    SceMiHandle handle,
    const char* clock_domain,
    uint64_t cycles
);

/**
 * Query the current cycle timestamp of a controlled clock domain.
 */
SCEMI_API uint64_t scemi_clock_current_cycle(
    SceMiHandle handle,
    const char* clock_domain
);

/**
 * Register a controlled clock domain with specific duty cycle and frequency.
 */
SCEMI_API int scemi_clock_register(
    SceMiHandle handle,
    const char* clock_domain,
    uint64_t period_ps,
    uint64_t duty_ps
);

#ifdef __cplusplus
}
#endif

#endif /* SCEMI_H */
