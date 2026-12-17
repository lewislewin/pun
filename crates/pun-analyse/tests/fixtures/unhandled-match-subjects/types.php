<?php

namespace UnhandledMatchSubjects;

final class Basket {}

final class Payment {}

final class Refund {}

/** @param class-string|null $type */
function nullableClassString(?string $type): string
{
    return match ($type) {
        Basket::class => 'order',
    };
}

/** @param class-string|null $type */
function nullArm(?string $type): string
{
    return match ($type) {
        Basket::class => 'order',
        null => 'none',
    };
}

function mixedSubject(mixed $value): string
{
    return match ($value) {
        true => 'Yes',
        false => 'No',
        null => '',
    };
}

function className(Payment|Refund $charge): int
{
    return match ($charge::class) {
        Payment::class => 1,
        Refund::class => 2,
    };
}

/** @param class-string|null $type */
function withDefault(?string $type): string
{
    return match ($type) {
        Basket::class => 'order',
        default => 'other',
    };
}
