<?php

namespace PunWrittenEagerRelations;

use App\User;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

use function PHPStan\Testing\assertType;

class Post extends Model
{
    public function comments(): HasMany
    {
        return $this->hasMany(User::class);
    }

    /** @return BelongsTo<User, $this> */
    public function author(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }
}

class Test
{
    public function load(): void
    {
        Post::query()->with(['comments' => function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\HasMany', $query);
        }]);
        Post::query()->with('comments', function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\HasMany', $query);
        });
        Post::query()->with(['author' => function ($query): void {
            assertType('Illuminate\Database\Eloquent\Relations\BelongsTo<App\User, PunWrittenEagerRelations\Post>', $query);
        }]);
    }
}
