<?php

namespace SwitchClosureScope;

final class Box {}

function closures(Box $box): void
{
    $first = function () use ($box): void {
        $box->label = 'first';
    };
    $second = function () use ($box): void {
        $box->label = 'second';
    };
    $first();
    $second();
}

function cases(Box $box, int $i): void
{
    switch ($i) {
        case 1:
            $box->label = 'one';

            return;
        case 2:
        case 3:
            $box->label = 'two';
            break;
        default:
            $box->label = 'other';
    }
    echo $box->label;
}

function withoutDefault(Box $box, int $i): void
{
    switch ($i) {
        case 1:
            $box->label = 'one';
            break;
    }
    echo $box->label;
}

function fallsThrough(Box $box, int $i): void
{
    switch ($i) {
        case 1:
            $box->label = 'one';
        case 2:
            echo $box->label;
            break;
    }
}

function intoClosures(Box $box): void
{
    $box->label = 'outer';
    echo $box->label;
    $closure = function () use ($box): void {
        echo $box->label;
    };
    $arrow = fn (): string => $box->label;
    $shadowed = fn (Box $box): string => $box->label;
    $closure();
}
