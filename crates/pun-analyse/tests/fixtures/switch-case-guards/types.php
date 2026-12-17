<?php

namespace SwitchCaseGuards;

class Item {}

function returning(Item $item, int $code): void
{
    switch ($code) {
        default:
        case 1:
            $item->canCancel = null;

            return;
        case 2:
            $item->canCancel = false;

            return;
    }
}

function throwing(Item $item, int $code): void
{
    switch ($code) {
        case 1:
            $item->canCancel = null;

            throw new \RuntimeException();
        case 2:
            echo $item->canCancel;
    }
}
