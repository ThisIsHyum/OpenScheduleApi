package repository

import (
	"context"
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"
	"github.com/ThisIsHyum/OpenScheduleApi/internal/filters"
)

type CollegeRepo interface {
	Create(ctx context.Context, college domain.College) (uint, error)
	Delete(ctx context.Context, parserId uint) error
	Get(ctx context.Context, collegeID uint) (domain.College, error)
	GetByName(ctx context.Context, name string) ([]domain.College, error)
	GetByToken(ctx context.Context, token string) (domain.College, error)
	GetAll(ctx context.Context) ([]domain.College, error)
	GetByGroupID(ctx context.Context, groupID uint) (domain.College, error)

	GetLastLessonDate(ctx context.Context, collegeID uint) (*time.Time, error)

	WithTx(tx Tx) CollegeRepo
}

type CampusRepo interface {
	CreateMany(ctx context.Context, campuses []domain.Campus) error
	GetByID(ctx context.Context, campusID uint) (domain.Campus, error)
	GetByName(ctx context.Context, collegeId uint, name string) ([]domain.Campus, error)
	GetByCollegeID(ctx context.Context, collegeID uint) ([]domain.Campus, error)
	GetByCollegeIDs(ctx context.Context, collegeIDs []uint) ([]domain.Campus, error)

	GetLastLessonDate(ctx context.Context, campusID uint) (*time.Time, error)

	WithTx(tx Tx) CampusRepo
}

type StudentGroupRepo interface {
	UpsertMany(ctx context.Context, groups []domain.StudentGroup) error
	GetByID(ctx context.Context, groupID uint) (domain.StudentGroup, error)
	GetByCampusID(ctx context.Context, campusID uint) ([]domain.StudentGroup, error)
	GetByCampusIDs(ctx context.Context, campusIDs []uint) ([]domain.StudentGroup, error)
	GetByCampusIDAndName(ctx context.Context, campusID uint, name string) ([]domain.StudentGroup, error)
	GetByCollegeIDAndName(ctx context.Context, collegeID uint, name string) ([]domain.StudentGroup, error)
	GetByCollegeID(ctx context.Context, collegeID uint) ([]domain.StudentGroup, error)

	GetLastLessonDate(ctx context.Context, groupID uint) (*time.Time, error)
}

type LessonRepo interface {
	Add(ctx context.Context, lessons []domain.Lesson) error
}

type ReplaceRepo interface {
	Add(ctx context.Context, replaces []domain.Replace) error
}

type ScheduleRepo interface {
	GetByCollegeID(ctx context.Context, collegeID uint, filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error)
	GetByCampusID(ctx context.Context, campusID uint, filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error)
	GetByGroupID(ctx context.Context, groupID uint, filter filters.ScheduleFilter) ([]domain.Lesson, []domain.Replace, error)
}

type CallRepo interface {
	UpsertMany(ctx context.Context, calls []domain.Call) error
	GetByCollegeID(ctx context.Context, collegeID uint) ([]domain.Call, error)
}

type Tx interface {
	Commit() error
	Rollback() error
	DB() any
}

type CreateTx func() (Tx, error)

type Repos struct {
	CollegeRepo      CollegeRepo
	CallRepo         CallRepo
	StudentGroupRepo StudentGroupRepo
	LessonRepo       LessonRepo
	ReplaceRepo      ReplaceRepo
	CampusRepo       CampusRepo
	ScheduleRepo     ScheduleRepo
	CreateTx         CreateTx
}
