//! Papá Noel: red cap and coat, ivory beard/cuffs, peach skin and gold buckle.
//! Shares the retained sprite renderer and every event/companion choreography.
use super::{Face, Mark, Patch, Pet};

pub(super) const SANTA: Pet = Pet {
    half: &[
        ".........kkkkkkk..........",
        ".......kkEEEEECkk.........",
        "......kEECCCCCCCkk........",
        ".....kECCCCCCCCCCkk.......",
        "....kECCCCCCCCCCCCk.......",
        "...kECCCCCCCCDCCCCkk......",
        "...kCCCCCCCCDDkCCCCCk.kk..",
        "...kCDDDDDDDDDkkDCCCkkjjjk",
        "..kkjjjjjjjjjjjjjjk.jkjjsk",
        "..kjjjjjjjjjjjjjjjjkj.ksk.",
        "..ksssssssssssssssskj..k..",
        "..kkjNNNNNNNNNNNNNNkk.....",
        ".kNkjNNNNNNNNNNNNNNkNk....",
        ".kNkjNNNNNNNNNNNNNNkNk....",
        ".kkkjNggNNNNNNNNggjkkk....",
        "..kjjjjjjjjNNjjjjjjjk.....",
        "..kjjjjjjjssjjjjjjjjk.....",
        "..kjjjjjssjjssjjjjjjk.....",
        "...ksjjjjjjjjjjjjjjsk.....",
        "...kssjjjjjjjjjjjjssk.....",
        "...kCssjjjjjjjjjjssCk.....",
        "..kCCCssjjjjjjssCCCCk.....",
        "..kECCCCssssssCCCCCDk.....",
        ".kECCCkCCCCCCCCCCkCDk.....",
        ".kjjjjkCCCGGGGCCCkjjjk....",
        ".ksssskkkkGkkGkkkkkssk....",
        "..kNNkCCCCGGGGkCCCCkNNk...",
        "..kkkkDCCCCCCCCCCCCkkkk...",
        "......kkkk....kkkk........",
    ],
    patches: &[],
    // Alternate the boot at the same stepping cadence as the other pets.
    step: &[(27, 6, &["kkkk", "    "])],
    face,
    pose,
};

fn face(face: Face) -> (&'static [Mark], &'static [Mark]) {
    const NEUTRAL: &[Mark] = &[
        (11, 8, b'e'),
        (11, 9, b'e'),
        (12, 8, b'e'),
        (12, 9, b'e'),
        (13, 8, b'e'),
        (13, 9, b'e'),
    ];
    const HAPPY: &[Mark] = &[(12, 7, b'e'), (11, 8, b'e'), (11, 9, b'e'), (12, 10, b'e')];
    const SAD: &[Mark] = &[(11, 7, b'e'), (12, 8, b'e'), (11, 9, b'e')];
    const SLEEP: &[Mark] = &[(12, 7, b'e'), (12, 8, b'e'), (12, 9, b'e')];
    match face {
        Face::Neutral => (NEUTRAL, &[(17, 11, b's'), (17, 12, b's')]),
        Face::Happy => (
            HAPPY,
            &[
                (17, 10, b'e'),
                (17, 11, b'e'),
                (17, 12, b'e'),
                (17, 13, b'e'),
                (18, 11, b'm'),
                (18, 12, b'm'),
            ],
        ),
        Face::Love => (
            HAPPY,
            &[
                (13, 6, b'g'),
                (13, 7, b'g'),
                (13, 16, b'g'),
                (13, 17, b'g'),
                (17, 11, b'm'),
                (17, 12, b'm'),
            ],
        ),
        Face::Sad => (
            SAD,
            &[
                (13, 17, b'b'),
                (14, 17, b'B'),
                (17, 11, b'e'),
                (17, 12, b'e'),
            ],
        ),
        Face::Sleep => (SLEEP, &[(17, 11, b'm'), (17, 12, b'm')]),
    }
}

fn pose(face: Face, step: bool) -> &'static [Patch] {
    match (face, step) {
        // A raised peach hand with a white cuff, as in the reference. The
        // second step lifts the hand; it never shifts the face or beard.
        (Face::Happy | Face::Love, false) => &[
            (23, 21, &["     ", "     ", "     ", "     ", "     "]),
            (
                18,
                21,
                &[
                    ".kk..", "kNNk.", ".kNNk", "..kk.", ".kjk.", "kCCk.", "kCDk.", ".kk..",
                ],
            ),
        ],
        (Face::Happy | Face::Love, true) => &[
            (23, 21, &["     ", "     ", "     ", "     ", "     "]),
            (
                17,
                21,
                &[
                    ".kk..", "kNNk.", ".kNNk", "..kk.", ".kjk.", "kCCk.", "kCDk.", ".kk..",
                ],
            ),
        ],
        _ => &[],
    }
}
