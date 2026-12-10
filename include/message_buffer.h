/*
 * Message buffers. Each message carries a length prefix.
 *
 * @relation(SRS-BUF-004)
 */
#ifndef INC_MESSAGE_BUFFER_H
#define INC_MESSAGE_BUFFER_H

/* @relation(IRS-API-003) This header is part of the IF-API header set. */

#include "stream_buffer.h"

typedef StreamBufferHandle_t MessageBufferHandle_t;

MessageBufferHandle_t xMessageBufferCreate(size_t xBufferSizeBytes);
size_t xMessageBufferSend(MessageBufferHandle_t xMessageBuffer, const void *pvTxData, size_t xDataLengthBytes, TickType_t xTicksToWait);
size_t xMessageBufferReceive(MessageBufferHandle_t xMessageBuffer, void *pvRxData, size_t xBufferLengthBytes, TickType_t xTicksToWait);

#endif
