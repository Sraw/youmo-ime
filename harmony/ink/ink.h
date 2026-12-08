/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// libyoumo_ink.so: the handwriting recognizers' runtime, dlopened when handwriting is first used. It runs a model on
// numbers and no more: where a model lies in the text pack (youmo-pack's DataSource::open_region), ink's features and
// the scores' weighing are the engine's.

#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct youmo_ink_model youmo_ink_model;

// The ORT model lying in [fd] from [offset] for [length] bytes, mapped and read in place: any offset, and [fd] may be
// closed after. NULL if it is past the file's end or onnxruntime refuses it. What fails, here and in youmo_ink_run,
// puts why in [why], cut to its [why_size] bytes with the NUL.
youmo_ink_model *youmo_ink_open(int fd, uint64_t offset, uint64_t length, char *why, size_t why_size);

// [x], of [shape]'s [rank] dimensions, run through the model: its scores into [scores], exactly [count] of them.
// 0, or -1 with nothing of [scores] to be used. Any thread, but not while it is being closed.
int youmo_ink_run(youmo_ink_model *model, const float *x, const int64_t *shape, size_t rank, float *scores,
                  size_t count, char *why, size_t why_size);

void youmo_ink_close(youmo_ink_model *model);

#ifdef __cplusplus
}
#endif
