<?php

namespace PunUnionRelationProperties;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

use function PHPStan\Testing\assertType;

final class Owner extends Model {}

final class Payment extends Model
{
    /** @return BelongsTo<Owner, $this> */
    public function owner(): BelongsTo
    {
        return $this->belongsTo(Owner::class);
    }
}

final class Item extends Model {}

function read(Payment|Item $either, Payment $payment): void
{
    assertType('PunUnionRelationProperties\Owner|null', $payment->owner);
    assertType('PunUnionRelationProperties\Owner|null', $either->owner);
}
