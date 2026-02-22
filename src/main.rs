use std::array;
use glutin_window::GlutinWindow as Window;
use opengl_graphics::{
    GlGraphics, 
    OpenGL, 
    Texture, 
    TextureSettings
};
use piston::{
    window::WindowSettings,
    input::{
        RenderArgs,
        RenderEvent
    },
    event_loop::{
        Events,
        EventSettings
    },
    ButtonEvent,
    Button,
    MouseButton,
    ButtonState,
    MouseCursorEvent
};

const WHITE: u8 = 0;
const BLACK: u8 = 1;
const SEA: [f32; 4] = [0x40 as f32 / 0xff as f32, 0x91 as f32 / 0xff as f32, 0x6c as f32 / 0xff as f32, 0.4];

#[derive(Copy, Clone)]
struct Piece {
    kind: PieceKind,
    player: u8,
    dragged: bool
}

#[derive(Copy, Clone)]
#[repr(u8)]
enum PieceKind {
    Pawn,
    Bishop,
    Knight,
    Rook,
    Queen,
    King,
}

struct State {
    turn: u8, // whose turn it is
    dragged_pos: Option<usize>, // index of currently dragged piece
    moves: Vec<usize>, // possible moves for currently dragged piece 
    castlings: [bool; 4] 
}
struct Board {
    tiles: [Option<Piece>; 64],
    state: State
}

pub struct App {
    gl: GlGraphics, 
    board: Board,
    textures: [Texture; 12],
    mouse_pos: [f64; 2]
}

impl Board {
    fn init() -> Self {
        let mut tiles: [Option<Piece>; 64] = [None; 64];
        
        let dragged = false;
        //pawns
        for i in 0..8 {
            tiles[i + 8 * 1] = Some(Piece { kind: PieceKind::Pawn, player: BLACK, dragged });
            tiles[i + 8 * 6] = Some(Piece { kind: PieceKind::Pawn, player: WHITE, dragged });
        }

        //rooks
        for i in [0, 7] {
            tiles[i] = Some(Piece { kind: PieceKind::Rook, player: BLACK, dragged });
            tiles[i + 8 * 7] = Some(Piece { kind: PieceKind::Rook, player: WHITE, dragged });
        }

        //knights
        for i in [1, 6] {
            tiles[i] = Some(Piece { kind: PieceKind::Knight, player: BLACK, dragged });
            tiles[i + 8 * 7] = Some(Piece { kind: PieceKind::Knight, player: WHITE, dragged });
        }

        //bishops
        for i in [2, 5] {
            tiles[i] = Some(Piece { kind: PieceKind::Bishop, player: BLACK, dragged });
            tiles[i + 8 * 7] = Some(Piece { kind: PieceKind::Bishop, player: WHITE, dragged });
        }

        //queens
        tiles[3] = Some(Piece { kind: PieceKind::Queen, player: BLACK, dragged });
        tiles[3 + 8 * 7] = Some(Piece { kind: PieceKind::Queen, player: WHITE, dragged });

        //kings
        tiles[4] = Some(Piece { kind: PieceKind::King, player: BLACK, dragged });
        tiles[4 + 8 * 7] = Some(Piece { kind: PieceKind::King, player: WHITE, dragged });

        Board { 
            tiles, 
            state: State {
                dragged_pos: None, 
                moves: Vec::with_capacity(20), 
                turn: WHITE,
                castlings: [true; 4]
            }
        }
    }
}


impl Piece {
    fn moves(&self, pos: usize, tiles: [Option<Piece>; 64]) -> Vec<usize> {
        let mut moves: Vec<usize> = vec![]; // all possible moves

        let x = pos as i32 % 8;
        let y = pos as i32 / 8;

        use PieceKind::*;
        match self.kind {
            Pawn => {
                let d = if self.player == WHITE { 1 } else { -1 }; //determine direction of piece

                for (dx, dy) in [(-1, -1 * d), (1, -1 * d)] {
                    let nx = x + dx; // new x
                    let ny = y + dy; // new y

                    if nx < 0 || nx > 7 || ny < 0 || ny > 7 {
                        continue;
                    }

                    let index =  ny as usize * 8 + nx as usize;
                    match tiles[index] {
                        Some(ref piece) => {
                            if self.player != piece.player {
                                moves.push(index);
                            }
                        }
                        None => {}
                    }
                }
                for dy in [-1 * d, -2 * d] {
                    let ny = y + dy;

                    if ny < 0 {
                        break;
                    }

                    let index =  ny as usize * 8 + x as usize;
                    match tiles[index] {
                        Some(_) => {
                            break;
                        }
                        None => {
                            moves.push(index);
                        }
                    }
                    // double forward
                    if self.player == WHITE {
                        if y != 6 {
                            break;
                        }
                    } else {
                        if y != 1 {
                            break;
                        }
                    }
                }
                //TODO: EN PASSANT
            },
            Bishop => {
                self.diagonal(pos, &tiles, &mut moves);
            },
            Knight => {
                for (dx , dy) in [(1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2), (1, 2), (2, 1), (2, -1)] {
                    let nx = x + dx; // new x
                    let ny = y + dy; // new y

                    if nx < 0 || nx > 7 || ny < 0 || ny > 7 || self.check_add((ny as usize) * 8 + nx as usize, &tiles, &mut moves) {
                        continue;
                    }
                }
            },
            Rook => {
                self.hv(pos, &tiles, &mut moves);
            },
            Queen => {
                self.diagonal(pos, &tiles, &mut moves);
                self.hv(pos, &tiles, &mut moves);
            },
            King => {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        if dy == 0 && dx == 0 {
                            continue;
                        }
                        let nx = x + dx; // new x
                        let ny = y + dy; // new y

                        if nx < 0 || nx > 7 || ny < 0 || ny > 7 || self.check_add((ny as usize) * 8 + nx as usize, &tiles, &mut moves) {
                            continue;
                        }
                    }
                }
                //TODO: CASTLING
            }
        }
        moves
    }
    fn check_add(&self, pos: usize, tiles: &[Option<Piece>; 64], moves: &mut Vec<usize>) -> bool {
        match tiles[pos] {
            Some(ref piece) => {
                if self.player != piece.player {
                    moves.push(pos);
                }
                true
            },
            None => {
                moves.push(pos);
                false
            }
        }
    }
    fn diagonal(&self, pos: usize, tiles: &[Option<Piece>; 64], moves: &mut Vec<usize>) {
        let x = pos % 8;
        let y = pos / 8;

        for i in 1..8 {
            // left up
            if x + 1 - i <= 0 || y + 1 - i <= 0 || self.check_add((y - i) * 8 + x - i, &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // left down
            if x + 1 - i <= 0 || y + i > 7 || self.check_add((y + i) * 8 + x - i, &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // right up
            if x + i > 7 || y + 1 - i <= 0 || self.check_add((y - i) * 8 + x + i, &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // right down
            if x + i > 7 || y + i > 7 || self.check_add((y + i) * 8 + x + i, &tiles, moves) {
                break;
            }
        }
    }
    fn hv(&self, pos: usize, tiles: &[Option<Piece>; 64], moves: &mut Vec<usize>) {
        // funcion name: horizontal & vertical moves
        let x = pos % 8;
        let y = pos / 8;

        for i in 1..8 {
            // up
            if y + 1 - i <= 0 || self.check_add((y - i) * 8 + x, &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // down
            if y + i > 7 || self.check_add((y + i) * 8 + x , &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // right
            if x + i > 7 || self.check_add(y * 8 + x + i, &tiles, moves) {
                break;
            }
        }

        for i in 1..8 {
            // left
            if x + 1 - i <= 0 || self.check_add(y * 8 + x - i, &tiles, moves) {
                break;
            }
        }
    } 
}

impl App {
    fn render(&mut self, args: &RenderArgs) {
        use graphics::*;

        const BLACK: [f32; 4] = [0.4, 0.27, 0.23, 1.0];
        const WHITE: [f32; 4] = [0.96, 0.90, 0.75, 1.0];

        self.gl.draw(args.viewport(), |c, gl| {
            clear(BLACK, gl);

            let mut piece_dragged = None; // index of dragged piece
            for i in 0..64 {
                // WHITE AND BLACK TILES
                let x = (i % 8) as f64 * 100.0;
                let y = (i / 8) as f64 * 100.0;
                
                let square = rectangle::square(x, y, 100.0);
                let column = i / 8;
                let color = if column % 2 == 0 { 
                    if i % 2 == 0 { WHITE } else { BLACK }
                } else {
                    if i % 2 == 0 { BLACK } else { WHITE }
                };

                rectangle(color, square, c.transform, gl);

                // BOARD
                let piece = match self.board.tiles[i] {
                    Some(ref p) => p,
                    None => continue
                };
                let pos = match piece.dragged {
                    true => {
                        piece_dragged = Some(i);
                        continue
                    },
                    false => [x, y]
                };
                
                let image = Image::new().rect(rectangle::square(pos[0], pos[1], 100.0));
                let texture = &self.textures[piece.kind as usize + 6 * piece.player as usize];
                
                image.draw(texture, &DrawState::default(), c.transform, gl);
            }

            // possible moves for dragged piece
            for &i in self.board.state.moves.iter() {
                let x = (i % 8) as f64 * 100.0;
                let y = (i / 8) as f64 * 100.0;

                let square = rectangle::square(x + 42.5, y + 42.5, 100.0/6.0);
                circle_arc(SEA, 100.0/12.0, 0.0, 6.4, square, c.transform, gl);
            }

            // we want to render dragged piece over all other pieces
            if let Some(i) = piece_dragged {
                let piece = self.board.tiles[i].unwrap();

                let image = Image::new().rect(rectangle::square(self.mouse_pos[0] - 50.0, self.mouse_pos[1] - 50.0, 100.0));
                let texture = &self.textures[piece.kind as usize + 6 * piece.player as usize];
                
                image.draw(texture, &DrawState::default(), c.transform, gl);
            }

        });
    }
    fn mouse_pressed(&mut self) {
        let pos = self.mouse_pos[0] as usize / 100 + (self.mouse_pos[1] as usize / 100) * 8;
        let tiles = self.board.tiles.clone();
        
        let tile = &mut self.board.tiles[pos];
        match tile {
            Some(ref mut piece) => {
                if piece.player != self.board.state.turn {
                    return;
                }
                piece.dragged = true;
                self.board.state.dragged_pos = Some(pos);

                self.board.state.moves = piece.moves(pos, tiles);
            }
            None => return
        }
    }
    fn mouse_released(&mut self) {
        let pos = self.mouse_pos[0] as usize / 100 + (self.mouse_pos[1] as usize / 100) * 8;

        match self.board.state.dragged_pos {
            Some(index) => {
                self.board.tiles[index].as_mut().unwrap().dragged = false;
                self.board.state.dragged_pos = None;

                if index == pos || !self.board.state.moves.contains(&pos) {
                    self.board.state.moves.clear();
                    return;
                } else if self.board.state.turn == WHITE {
                    self.board.state.turn = BLACK;
                } else {
                    self.board.state.turn = WHITE;
                }
                self.board.state.moves.clear();
                self.board.tiles[pos] = self.board.tiles[index].take();
            },
            None => return
        }
    }
}

fn main() {
    let mut x: &dyn std::fmt::Debug = &"a";
    println!("{:?}", x); // "a"
    x = &5;
    println!("{:?}", x); // 5

    let opengl = OpenGL::V3_2;

    let mut window: Window = WindowSettings::new("chess", [800, 800])
        .graphics_api(opengl)
        .exit_on_esc(true)
        .build()
        .unwrap();

    let textures: [Texture; 12] = array::from_fn(|i| {
        Texture::from_path(format!("assets/{}.png", i), &TextureSettings::new()).unwrap()
    });

    let mut app = App {
        gl: GlGraphics::new(opengl),
        board: Board::init(),
        textures,
        mouse_pos: [400.0, 400.0]
    };

    let mut events = Events::new(EventSettings::new());
    while let Some(e) = events.next(&mut window) {
        if let Some(args) = e.render_args() {
            app.render(&args);
        }
        if let Some(pos) =  e.mouse_cursor_args() {
            app.mouse_pos = pos;
        }
        if let Some(args) = e.button_args() {
            match args.button {
                Button::Mouse(mouse_button) => {
                    if mouse_button == MouseButton::Left  {
                        if args.state == ButtonState::Press {
                            app.mouse_pressed();
                        } else {
                            app.mouse_released();
                        }
                    }
                }
                _ => continue
            }
        }
    }
}
